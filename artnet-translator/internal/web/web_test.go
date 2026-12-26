package web

import (
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func TestLogBufferLimit(t *testing.T) {
	l := &LogBuffer{}
	for i := range maxLogLines * 2 {
		fmt.Fprintf(l, "línea %d\n", i)
	}
	if n := len(l.lines); n < maxLogLines || n > maxLogLines*11/10 {
		t.Fatalf("líneas en memoria: %d", n)
	}
	last := l.Last(panelLogLines)
	if len(last) != panelLogLines || last[len(last)-1] != fmt.Sprintf("línea %d", maxLogLines*2-1) {
		t.Fatalf("últimas líneas incorrectas: %d", len(last))
	}
}

func TestExportLog(t *testing.T) {
	l := &LogBuffer{}
	for i := range panelLogLines * 2 {
		fmt.Fprintf(l, "línea %d\n", i)
	}
	r := httptest.NewRequest(http.MethodGet, "http://127.0.0.1:6455/api/log", nil)
	w := httptest.NewRecorder()
	Handler(nil, l, "test", nil, nil).ServeHTTP(w, r)
	body := w.Body.String()
	if w.Code != http.StatusOK || !strings.HasPrefix(body, "\uFEFFlínea 0\r\n") || strings.Count(body, "\r\n") != panelLogLines*2 {
		t.Fatalf("exportación incompleta: %d, %d líneas", w.Code, strings.Count(body, "\r\n"))
	}
}
