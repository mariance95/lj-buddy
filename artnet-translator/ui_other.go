//go:build !windows

package main

import (
	"os"
	"os/signal"
	"syscall"
)

func runUI(url string, quit <-chan struct{}, _ func(), noBrowser bool) {
	if !noBrowser {
		openBrowser(url)
	}
	sig := make(chan os.Signal, 1)
	signal.Notify(sig, os.Interrupt, syscall.SIGTERM)
	select {
	case <-sig:
	case <-quit:
	}
}
