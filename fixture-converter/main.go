// LJ Buddy Fixture Converter: converts fixture libraries between FreeStyler, grandMA2, dot2,
// Avolites Titan and LJ Buddy. Without arguments it opens its window; with arguments it
// works from the console.
package main

import (
	"flag"
	"fmt"
	"io/fs"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"time"

	"github.com/mariance95/lj-buddy/fixture-converter/internal/convert"
	"github.com/mariance95/lj-buddy/fixture-converter/internal/web"
)

const appName = "LJ Buddy Fixture Converter"

var version = "1.1.0"

type uiOptions struct {
	url  string
	show <-chan struct{}
	quit <-chan struct{}
}

func main() {
	if len(os.Args) > 1 {
		attachConsole()
	}
	target := flag.String("to", "", "formato de destino: freestyler, grandma2, dot2, avolites o ljbuddy")
	outDir := flag.String("out", "convertidos", "carpeta donde se guardan los archivos convertidos")
	httpAddr := flag.String("http", "127.0.0.1:6456", "dirección interna del panel")
	showVersion := flag.Bool("version", false, "mostrar la versión y salir")
	flag.Usage = func() {
		fmt.Fprintf(os.Stderr, "%s %s\n\nSin argumentos abre la ventana del programa.\nDesde la consola:\n  lj-buddy-fixture-converter -to avolites -out salida archivo.pff carpeta\\\n\n", appName, version)
		flag.PrintDefaults()
	}
	flag.Parse()
	if *showVersion {
		fmt.Println(appName, version)
		return
	}
	if flag.NArg() > 0 || *target != "" {
		os.Exit(runCLI(*target, *outDir, flag.Args()))
	}
	serve(*httpAddr)
}

func runCLI(target, outDir string, paths []string) int {
	valid := false
	for _, f := range convert.Formats {
		valid = valid || f.ID == target
	}
	if !valid || len(paths) == 0 {
		flag.Usage()
		return 2
	}
	var files []string
	for _, p := range paths {
		filepath.WalkDir(p, func(path string, d fs.DirEntry, err error) error {
			if err != nil {
				fmt.Fprintf(os.Stderr, "%s: %v\n", path, err)
				return nil
			}
			if !d.IsDir() && convert.Detect(path) != "" {
				files = append(files, path)
			}
			return nil
		})
	}
	inputs := make([]convert.Input, len(files))
	var wg sync.WaitGroup
	sem := make(chan struct{}, 32)
	for i, path := range files {
		wg.Add(1)
		sem <- struct{}{}
		go func() {
			defer func() { <-sem; wg.Done() }()
			data, err := os.ReadFile(path)
			if err != nil {
				fmt.Fprintf(os.Stderr, "%s: %v\n", path, err)
			}
			inputs[i] = convert.Input{Name: path, Data: data}
		}()
	}
	wg.Wait()
	if len(inputs) == 0 {
		fmt.Fprintln(os.Stderr, "No se encontraron archivos de fixtures.")
		return 1
	}
	res := convert.Run(inputs, target)
	if err := os.MkdirAll(outDir, 0o755); err != nil {
		fmt.Fprintln(os.Stderr, err)
		return 1
	}
	for _, f := range res.Files {
		if err := os.WriteFile(filepath.Join(outDir, f.Name), f.Data, 0o644); err != nil {
			fmt.Fprintln(os.Stderr, err)
			return 1
		}
	}
	failed := 0
	for _, it := range res.Items {
		if it.Error != "" {
			failed++
			fmt.Printf("✗ %s: %s\n", it.Source, it.Error)
			continue
		}
		fmt.Printf("✓ %s → %s\n", it.Source, strings.Join(it.Outputs, ", "))
		for _, w := range it.Warnings {
			fmt.Printf("    · %s\n", w)
		}
	}
	fmt.Printf("\n%d archivos leídos, %d con error, %d generados en %s\n", len(res.Items), failed, len(res.Files), outDir)
	if failed > 0 {
		return 1
	}
	return 0
}

func serve(addr string) {
	ln, err := listen(addr)
	if err != nil {
		if showExisting("http://" + addr + "/") {
			return
		}
		if ln, err = listen("127.0.0.1:0"); err != nil {
			fmt.Fprintln(os.Stderr, "No se pudo iniciar el panel:", err)
			os.Exit(1)
		}
	}
	url := "http://" + ln.Addr().String() + "/"
	quit := make(chan struct{})
	var once sync.Once
	show := make(chan struct{}, 1)
	showPanel := func() {
		select {
		case show <- struct{}{}:
		default:
		}
	}
	go func() {
		if err := http.Serve(ln, web.Handler(version, showPanel, func() { once.Do(func() { close(quit) }) })); err != nil {
			fmt.Fprintln(os.Stderr, err)
		}
	}()
	runUI(uiOptions{url: url, show: show, quit: quit})
}

// showExisting asks an instance that is already running to bring its window to the front.
func showExisting(url string) bool {
	allowForeground()
	req, err := http.NewRequest(http.MethodPost, url+"api/show", nil)
	if err != nil {
		return false
	}
	req.Header.Set("X-LJ-Buddy", "1")
	resp, err := (&http.Client{Timeout: 3 * time.Second}).Do(req)
	if err != nil {
		return false
	}
	resp.Body.Close()
	return resp.StatusCode == http.StatusNoContent
}

func openBrowser(url string) {
	var cmd *exec.Cmd
	switch runtime.GOOS {
	case "windows":
		cmd = exec.Command("rundll32", "url.dll,FileProtocolHandler", url)
	case "darwin":
		cmd = exec.Command("open", url)
	default:
		cmd = exec.Command("xdg-open", url)
	}
	_ = cmd.Start()
}
