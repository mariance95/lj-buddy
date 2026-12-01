package main

import (
	"context"
	"net"
	"os"
	"path/filepath"
	"runtime"
	"syscall"
	"unsafe"

	webview2 "github.com/jchv/go-webview2"
	"github.com/jchv/go-webview2/webviewloader"
)

var (
	user32                    = syscall.NewLazyDLL("user32.dll")
	kernel32                  = syscall.NewLazyDLL("kernel32.dll")
	pGetSystemMetrics         = user32.NewProc("GetSystemMetrics")
	pGetDpiForSystem          = user32.NewProc("GetDpiForSystem")
	pLoadImage                = user32.NewProc("LoadImageW")
	pSendMessage              = user32.NewProc("SendMessageW")
	pShowWindow               = user32.NewProc("ShowWindow")
	pIsIconic                 = user32.NewProc("IsIconic")
	pSetForegroundWindow      = user32.NewProc("SetForegroundWindow")
	pAllowSetForegroundWindow = user32.NewProc("AllowSetForegroundWindow")
	pGetModuleHandle          = kernel32.NewProc("GetModuleHandleW")
	pAttachConsole            = kernel32.NewProc("AttachConsole")
)

const (
	windowWidth, windowHeight = 1060, 860
	minWidth, minHeight       = 640, 520
)

// runUI shows the panel in the program's own window; closing it ends the program.
func runUI(ui uiOptions) {
	runtime.LockOSThread()
	if !runWindow(ui) {
		openBrowser(ui.url)
		<-ui.quit
	}
}

func runWindow(ui uiOptions) bool {
	if v, err := webviewloader.GetInstalledVersion(); err != nil || v == "" {
		return false
	}
	scale := 96
	if pGetDpiForSystem.Find() == nil {
		if dpi, _, _ := pGetDpiForSystem.Call(); dpi > 0 {
			scale = int(dpi)
		}
	}
	px := func(v int) int { return v * scale / 96 }
	screenW, _, _ := pGetSystemMetrics.Call(0)
	screenH, _, _ := pGetSystemMetrics.Call(1)
	width := min(px(windowWidth), int(screenW)-px(60))
	height := min(px(windowHeight), int(screenH)-px(100))

	w := webview2.NewWithOptions(webview2.WebViewOptions{
		DataPath:  filepath.Join(dataDir(), "webview"),
		AutoFocus: true,
		WindowOptions: webview2.WindowOptions{
			Title:  appName,
			Width:  uint(width),
			Height: uint(height),
			Center: true,
		},
	})
	if w == nil {
		return false
	}
	hwnd := uintptr(w.Window())
	setWindowIcon(hwnd)
	w.SetSize(min(px(minWidth), width), min(px(minHeight), height), webview2.HintMin)
	w.Navigate(ui.url)

	closed := make(chan struct{})
	go func() {
		for {
			select {
			case <-ui.show:
				w.Dispatch(func() { raiseWindow(hwnd) })
			case <-ui.quit:
				w.Destroy()
				return
			case <-closed:
				return
			}
		}
	}()
	w.Run()
	close(closed)
	return true
}

// setWindowIcon uses the icon embedded in the .exe (resource "APP" from go-winres).
func setWindowIcon(hwnd uintptr) {
	hinst, _, _ := pGetModuleHandle.Call(0)
	name, _ := syscall.UTF16PtrFromString("APP")
	const imageIcon, wmSetIcon = 1, 0x0080
	for _, ic := range []struct{ kind, metricX, metricY uintptr }{
		{0, 49, 50},
		{1, 11, 12},
	} {
		cx, _, _ := pGetSystemMetrics.Call(ic.metricX)
		cy, _, _ := pGetSystemMetrics.Call(ic.metricY)
		if h, _, _ := pLoadImage.Call(hinst, uintptr(unsafe.Pointer(name)), imageIcon, cx, cy, 0); h != 0 {
			pSendMessage.Call(hwnd, wmSetIcon, ic.kind, h)
		}
	}
}

func raiseWindow(hwnd uintptr) {
	if iconic, _, _ := pIsIconic.Call(hwnd); iconic != 0 {
		pShowWindow.Call(hwnd, 9)
	}
	pSetForegroundWindow.Call(hwnd)
}

func allowForeground() {
	pAllowSetForegroundWindow.Call(^uintptr(0))
}

// attachConsole lets the windowed .exe print to the console it was started from.
func attachConsole() {
	if _, err := os.Stdout.Stat(); err == nil {
		return
	}
	const attachParentProcess = ^uintptr(0)
	if r, _, _ := pAttachConsole.Call(attachParentProcess); r == 0 {
		return
	}
	if f, err := os.OpenFile("CONOUT$", os.O_WRONLY, 0); err == nil {
		os.Stdout, os.Stderr = f, f
	}
}

// listen opens the panel port exclusively: Windows otherwise lets a second instance bind
// the same address, and it would never find the first one.
func listen(addr string) (net.Listener, error) {
	lc := net.ListenConfig{Control: func(_, _ string, c syscall.RawConn) error {
		var serr error
		err := c.Control(func(fd uintptr) {
			const soExclusiveAddrUse = ^4
			serr = syscall.SetsockoptInt(syscall.Handle(fd), syscall.SOL_SOCKET, soExclusiveAddrUse, 1)
		})
		if err != nil {
			return err
		}
		return serr
	}}
	return lc.Listen(context.Background(), "tcp", addr)
}

func dataDir() string {
	if d, err := os.UserConfigDir(); err == nil {
		return filepath.Join(d, "LJBuddyFixtureConverter")
	}
	return os.TempDir()
}
