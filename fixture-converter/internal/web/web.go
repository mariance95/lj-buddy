// Package web serves the local converter panel.
package web

import (
	"crypto/rand"
	_ "embed"
	"encoding/hex"
	"encoding/json"
	"io"
	"mime"
	"net/http"
	"sync"

	"github.com/mariance95/lj-buddy/fixture-converter/internal/convert"
	"github.com/mariance95/lj-buddy/fixture-converter/internal/model"
)

//go:embed index.html
var indexHTML []byte

//go:embed creator.js
var creatorJS []byte

//go:embed creator.css
var creatorCSS []byte

type store struct {
	mu    sync.Mutex
	order []string
	zips  map[string]download
}

type download struct {
	name, kind string
	data       []byte
}

func (s *store) put(d download) string {
	b := make([]byte, 8)
	rand.Read(b)
	id := hex.EncodeToString(b)
	s.mu.Lock()
	defer s.mu.Unlock()
	s.zips[id] = d
	s.order = append(s.order, id)
	if len(s.order) > 10 {
		delete(s.zips, s.order[0])
		s.order = s.order[1:]
	}
	return id
}

func (s *store) get(id string) (download, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	d, ok := s.zips[id]
	return d, ok
}

// Handler builds the panel routes. show brings the window to the front and quit ends
// the program.
func Handler(version string, show, quit func()) http.Handler {
	var once sync.Once
	st := &store{zips: map[string]download{}}
	mux := http.NewServeMux()
	mux.HandleFunc("GET /{$}", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "text/html; charset=utf-8")
		w.Header().Set("Cache-Control", "no-store")
		w.Write(indexHTML)
	})
	static := func(body []byte, kind string) http.HandlerFunc {
		return func(w http.ResponseWriter, r *http.Request) {
			w.Header().Set("Content-Type", kind)
			w.Header().Set("Cache-Control", "no-store")
			w.Write(body)
		}
	}
	mux.HandleFunc("GET /creator.js", static(creatorJS, "text/javascript; charset=utf-8"))
	mux.HandleFunc("GET /creator.css", static(creatorCSS, "text/css; charset=utf-8"))
	mux.HandleFunc("POST /api/check", func(w http.ResponseWriter, r *http.Request) {
		req, ok := exportRequest(w, r)
		if !ok {
			return
		}
		_, results := convert.Export(req.Fixture, req.Targets)
		writeJSON(w, map[string]any{"results": results})
	})
	mux.HandleFunc("POST /api/export", func(w http.ResponseWriter, r *http.Request) {
		req, ok := exportRequest(w, r)
		if !ok {
			return
		}
		files, results := convert.Export(req.Fixture, req.Targets)
		out := map[string]any{"results": results, "files": len(files)}
		switch {
		case len(files) == 1:
			out["download"] = st.put(download{name: files[0].Name, kind: "application/octet-stream", data: files[0].Data})
		case len(files) > 1:
			zip, err := convert.Zip(files)
			if err != nil {
				http.Error(w, err.Error(), http.StatusInternalServerError)
				return
			}
			out["download"] = st.put(download{name: model.FileName(req.Fixture.Manufacturer+" "+req.Fixture.Name) + ".zip", kind: "application/zip", data: zip})
		}
		writeJSON(w, out)
	})
	mux.HandleFunc("GET /api/info", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, map[string]any{"version": version, "formats": convert.Formats})
	})
	mux.HandleFunc("POST /api/inspect", func(w http.ResponseWriter, r *http.Request) {
		inputs, ok := uploaded(w, r)
		if !ok {
			return
		}
		defer r.MultipartForm.RemoveAll()
		items, fixtures := convert.Inspect(inputs)
		writeJSON(w, map[string]any{"items": items, "fixtures": fixtures})
	})
	mux.HandleFunc("POST /api/convert", func(w http.ResponseWriter, r *http.Request) {
		inputs, ok := uploaded(w, r)
		if !ok {
			return
		}
		defer r.MultipartForm.RemoveAll()
		target := r.FormValue("target")
		res := convert.Run(inputs, target)
		out := map[string]any{"items": res.Items, "files": len(res.Files)}
		if len(res.Files) > 0 {
			zip, err := convert.Zip(res.Files)
			if err != nil {
				http.Error(w, err.Error(), http.StatusInternalServerError)
				return
			}
			out["download"] = st.put(download{name: "fixtures-" + target + ".zip", kind: "application/zip", data: zip})
		}
		writeJSON(w, out)
	})
	mux.HandleFunc("GET /api/download/{id}", func(w http.ResponseWriter, r *http.Request) {
		d, ok := st.get(r.PathValue("id"))
		if !ok {
			http.Error(w, "La descarga ya no está disponible; convertí de nuevo.", http.StatusNotFound)
			return
		}
		w.Header().Set("Content-Type", d.kind)
		w.Header().Set("Content-Disposition", mime.FormatMediaType("attachment", map[string]string{"filename": d.name}))
		w.Write(d.data)
	})
	mux.HandleFunc("POST /api/show", func(w http.ResponseWriter, r *http.Request) {
		if r.Header.Get("X-LJ-Buddy") != "1" {
			http.Error(w, "forbidden", http.StatusForbidden)
			return
		}
		show()
		w.WriteHeader(http.StatusNoContent)
	})
	mux.HandleFunc("POST /api/quit", func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(http.StatusNoContent)
		go once.Do(quit)
	})
	return mux
}

type exportBody struct {
	Fixture model.Fixture `json:"fixture"`
	Targets []string      `json:"targets"`
}

func exportRequest(w http.ResponseWriter, r *http.Request) (exportBody, bool) {
	var req exportBody
	if err := json.NewDecoder(io.LimitReader(r.Body, 32<<20)).Decode(&req); err != nil {
		http.Error(w, "Datos del fixture inválidos: "+err.Error(), http.StatusBadRequest)
		return req, false
	}
	return req, true
}

func uploaded(w http.ResponseWriter, r *http.Request) ([]convert.Input, bool) {
	if err := r.ParseMultipartForm(64 << 20); err != nil {
		http.Error(w, "No se pudieron recibir los archivos: "+err.Error(), http.StatusBadRequest)
		return nil, false
	}
	var inputs []convert.Input
	for _, fh := range r.MultipartForm.File["files"] {
		f, err := fh.Open()
		if err != nil {
			continue
		}
		data, _ := io.ReadAll(f)
		f.Close()
		inputs = append(inputs, convert.Input{Name: fh.Filename, Data: data})
	}
	return inputs, true
}

func writeJSON(w http.ResponseWriter, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Cache-Control", "no-store")
	json.NewEncoder(w).Encode(v)
}
