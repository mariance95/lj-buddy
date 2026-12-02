package main

import (
	_ "embed"
	"log"
	"path/filepath"
	"runtime"

	"fyne.io/systray"
	"github.com/jchv/go-webview2"
	"github.com/mariance95/lj-buddy/artnet-translator/internal/engine"
)

//go:embed assets/icon.ico
var trayIcon []byte

// runUI abre el panel en una ventana propia (WebView2, incluido en Windows 10 y 11). Si WebView2
// no está disponible, queda el icono en la bandeja y el panel en el navegador.
func runUI(url string, quit <-chan struct{}, requestQuit func(), noBrowser bool) {
	runtime.LockOSThread()
	window := webview2.NewWithOptions(webview2.WebViewOptions{
		AutoFocus: true,
		DataPath:  filepath.Join(engine.ConfigDir(), "webview"),
		WindowOptions: webview2.WindowOptions{
			Title:  "LJ Buddy ArtNet Translator",
			Width:  1100,
			Height: 780,
			IconId: 1,
			Center: true,
		},
	})
	if window == nil {
		log.Print("WebView2 no disponible: se abre el panel en el navegador")
		if !noBrowser {
			openBrowser(url)
		}
		runTray(url, quit, requestQuit)
		return
	}
	defer window.Destroy()
	go func() {
		<-quit
		window.Dispatch(window.Terminate)
	}()
	window.SetSize(1100, 780, webview2.HintMin)
	window.Navigate(url)
	window.Run()
	requestQuit()
}

// runTray muestra el icono en la bandeja del sistema.
func runTray(url string, quit <-chan struct{}, requestQuit func()) {
	systray.Run(func() {
		systray.SetIcon(trayIcon)
		systray.SetTitle("LJ Buddy ArtNet Translator")
		systray.SetTooltip("LJ Buddy ArtNet Translator")
		open := systray.AddMenuItem("Abrir panel", "Abre el panel de control en el navegador")
		systray.AddSeparator()
		exit := systray.AddMenuItem("Salir", "Detiene el puente y cierra LJ Buddy ArtNet Translator")
		go func() {
			for {
				select {
				case <-open.ClickedCh:
					openBrowser(url)
				case <-exit.ClickedCh:
					requestQuit()
				case <-quit:
					systray.Quit()
					return
				}
			}
		}()
	}, func() {})
}
