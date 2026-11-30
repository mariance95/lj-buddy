// LJ Buddy Fixture Converter: converts fixture libraries between FreeStyler, grandMA2, dot2,
// Avolites Titan and LJ Buddy. Without arguments it opens a local web panel.
package main

import (
	"flag"
	"fmt"
	"io/fs"
	"net"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"sync"

	"github.com/mariance95/lj-buddy/fixture-converter/internal/convert"
	"github.com/mariance95/lj-buddy/fixture-converter/internal/web"
)

var version = "1.0.0"

func main() {
	target := flag.String("to", "", "formato de destino: freestyler, grandma2, dot2, avolites o ljbuddy")
	outDir := flag.String("out", "convertidos", "carpeta donde se guardan los archivos convertidos")
	httpAddr := flag.String("http", "127.0.0.1:6456", "dirección del panel web local")
	noBrowser := flag.Bool("no-browser", false, "no abrir el navegador al iniciar")
	showVersion := flag.Bool("version", false, "mostrar la versión y salir")
	flag.Usage = func() {
		fmt.Fprintf(os.Stderr, "LJ Buddy Fixture Converter %s\n\nSin argumentos abre el panel en el navegador.\nDesde la consola:\n  lj-buddy-fixture-converter -to avolites -out salida archivo.pff carpeta\\\n\n", version)
		flag.PrintDefaults()
	}
	flag.Parse()
	if *showVersion {
		fmt.Println("LJ Buddy Fixture Converter", version)
		return
	}
	if flag.NArg() > 0 || *target != "" {
		os.Exit(runCLI(*target, *outDir, flag.Args()))
	}
	serve(*httpAddr, !*noBrowser)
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

func serve(addr string, browser bool) {
	ln, err := net.Listen("tcp", addr)
	if err != nil {
		ln, err = net.Listen("tcp", "127.0.0.1:0")
		if err != nil {
			fmt.Fprintln(os.Stderr, "No se pudo abrir el panel:", err)
			os.Exit(1)
		}
	}
	url := "http://" + ln.Addr().String() + "/"
	quit := make(chan struct{})
	go func() {
		if err := http.Serve(ln, web.Handler(version, func() { close(quit) })); err != nil {
			fmt.Fprintln(os.Stderr, err)
		}
	}()
	fmt.Printf("LJ Buddy Fixture Converter %s\nPanel abierto en %s\nCerrá esta ventana (o tocá Salir en el panel) para terminar.\n", version, url)
	if browser {
		openBrowser(url)
	}
	<-quit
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
