//go:build !windows

package main

import (
	"net"
	"os"
	"os/signal"
	"syscall"
)

// runUI, outside Windows, shows the panel in the browser.
func runUI(ui uiOptions) {
	openBrowser(ui.url)
	sig := make(chan os.Signal, 1)
	signal.Notify(sig, os.Interrupt, syscall.SIGTERM)
	for {
		select {
		case <-ui.show:
			openBrowser(ui.url)
		case <-sig:
			return
		case <-ui.quit:
			return
		}
	}
}

func listen(addr string) (net.Listener, error) { return net.Listen("tcp", addr) }

func allowForeground() {}

func attachConsole() {}
