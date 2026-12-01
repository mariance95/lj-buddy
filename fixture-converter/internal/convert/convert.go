// Package convert detects input formats, merges modes of the same fixture and writes the
// requested target format.
package convert

import (
	"archive/zip"
	"bytes"
	"fmt"
	"io"
	"path"
	"runtime"
	"sort"
	"strings"
	"sync"

	"github.com/mariance95/lj-buddy/fixture-converter/internal/avolites"
	"github.com/mariance95/lj-buddy/fixture-converter/internal/freestyler"
	"github.com/mariance95/lj-buddy/fixture-converter/internal/ljbuddy"
	"github.com/mariance95/lj-buddy/fixture-converter/internal/ma2"
	"github.com/mariance95/lj-buddy/fixture-converter/internal/model"
)

type Format struct {
	ID, Name, Extensions string
}

var Formats = []Format{
	{"freestyler", "FreeStyler DMX", ".pff (fxt + imágenes)"},
	{"grandma2", "grandMA2", ".xml"},
	{"dot2", "dot2", ".xml"},
	{"avolites", "Avolites Titan", ".d4"},
	{"ljbuddy", "LJ Buddy", ".json"},
}

func FormatName(id string) string {
	for _, f := range Formats {
		if f.ID == id {
			return f.Name
		}
	}
	return id
}

type Input struct {
	Name string
	Data []byte
}

type File struct {
	Name string
	Data []byte
}

type Item struct {
	Source   string   `json:"source"`
	Format   string   `json:"format"`
	Fixture  string   `json:"fixture,omitempty"`
	Modes    int      `json:"modes,omitempty"`
	Outputs  []string `json:"outputs,omitempty"`
	Warnings []string `json:"warnings,omitempty"`
	Error    string   `json:"error,omitempty"`
}

type Result struct {
	Items []Item
	Files []File
}

// Detect returns the format id of a file name, or "" when it is not a fixture file.
func Detect(name string) string {
	switch strings.ToLower(path.Ext(name)) {
	case ".pff", ".fxt":
		return "freestyler"
	case ".d4":
		return "avolites"
	case ".xml", ".xmlp":
		return "grandma2"
	case ".json":
		return "ljbuddy"
	case ".zip":
		return "zip"
	}
	return ""
}

func read(in Input, rep *model.Report) (model.Fixture, string, error) {
	format := Detect(in.Name)
	var (
		f   model.Fixture
		err error
	)
	switch format {
	case "freestyler":
		if strings.EqualFold(path.Ext(in.Name), ".pff") {
			f, err = freestyler.ReadPackageFixture(in.Data, rep)
		} else {
			f, err = freestyler.Read(in.Data, rep)
		}
	case "avolites":
		f, err = avolites.Read(in.Data, rep)
	case "grandma2":
		f, err = ma2.Read(in.Data, rep)
	case "ljbuddy":
		f, err = ljbuddy.Read(in.Data)
	default:
		err = fmt.Errorf("formato no reconocido (se aceptan .pff, .fxt, .xml, .xmlp, .d4, .json y .zip)")
	}
	return f, format, err
}

func expand(inputs []Input) []Input {
	var out []Input
	for _, in := range inputs {
		if Detect(in.Name) != "zip" {
			out = append(out, in)
			continue
		}
		z, err := zip.NewReader(bytes.NewReader(in.Data), int64(len(in.Data)))
		if err != nil {
			out = append(out, Input{Name: in.Name})
			continue
		}
		for _, zf := range z.File {
			if zf.FileInfo().IsDir() || Detect(zf.Name) == "" || Detect(zf.Name) == "zip" {
				continue
			}
			rc, err := zf.Open()
			if err != nil {
				continue
			}
			data, _ := io.ReadAll(io.LimitReader(rc, 64<<20))
			rc.Close()
			out = append(out, Input{Name: in.Name + "/" + zf.Name, Data: data})
		}
	}
	return out
}

type group struct {
	fixture model.Fixture
	items   []int
	sources []string
}

type parsed struct {
	fixture model.Fixture
	format  string
	err     error
	rep     *model.Report
}

func parallel(n int, work func(i int)) {
	jobs := make(chan int)
	var wg sync.WaitGroup
	for w := 0; w < runtime.NumCPU(); w++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for i := range jobs {
				work(i)
			}
		}()
	}
	for i := 0; i < n; i++ {
		jobs <- i
	}
	close(jobs)
	wg.Wait()
}

// Loaded is a fixture read from one or more files (several MA files hold one mode each).
type Loaded struct {
	Fixture model.Fixture `json:"fixture"`
	Sources []string      `json:"sources"`
	Formats []string      `json:"formats"`
}

// Inspect reads every input and returns the fixtures it contains, merged like Run does.
func Inspect(inputs []Input) ([]Item, []Loaded) {
	items, groups := load(inputs)
	out := make([]Loaded, len(groups))
	for i, g := range groups {
		out[i] = Loaded{Fixture: g.fixture, Sources: g.sources}
		for _, it := range g.items {
			out[i].Formats = appendUnique(out[i].Formats, items[it].Format)
		}
	}
	return items, out
}

// Run converts every input to the target format.
func Run(inputs []Input, target string) Result {
	items, groups := load(inputs)
	return finish(Result{Items: items}, groups, target)
}

func load(inputs []Input) ([]Item, []*group) {
	var items []Item
	var groups []*group
	byKey := map[string]*group{}
	all := expand(inputs)
	results := make([]parsed, len(all))
	parallel(len(all), func(i int) {
		rep := &model.Report{}
		f, format, err := read(all[i], rep)
		results[i] = parsed{f, format, err, rep}
	})
	for i, in := range all {
		item := Item{Source: in.Name}
		f, format, err, rep := results[i].fixture, results[i].format, results[i].err, results[i].rep
		item.Format = FormatName(format)
		if err != nil {
			item.Error = err.Error()
			items = append(items, item)
			continue
		}
		item.Fixture = strings.TrimSpace(f.Manufacturer + " " + f.Name)
		item.Modes = len(f.Modes)
		item.Warnings = rep.Warnings
		items = append(items, item)
		idx := len(items) - 1
		g := byKey[f.Key()]
		if g == nil {
			g = &group{fixture: f}
			byKey[f.Key()] = g
			groups = append(groups, g)
		} else {
			mergeModes(&g.fixture, f)
		}
		g.items = append(g.items, idx)
		g.sources = append(g.sources, path.Base(in.Name))
	}
	return items, groups
}

func finish(res Result, groups []*group, target string) Result {
	written := make([][]File, len(groups))
	reports := make([]*model.Report, len(groups))
	parallel(len(groups), func(i int) {
		reports[i] = &model.Report{}
		written[i] = write(groups[i].fixture, target, strings.Join(groups[i].sources, ", "), reports[i])
	})
	used := map[string]bool{}
	for gi, g := range groups {
		rep, files := reports[gi], written[gi]
		var names []string
		for _, f := range files {
			f.Name = unique(used, f.Name)
			names = append(names, f.Name)
			res.Files = append(res.Files, f)
		}
		for _, i := range g.items {
			res.Items[i].Outputs = names
			for _, w := range rep.Warnings {
				res.Items[i].Warnings = appendUnique(res.Items[i].Warnings, w)
			}
		}
	}
	return res
}

func appendUnique(list []string, s string) []string {
	for _, x := range list {
		if x == s {
			return list
		}
	}
	return append(list, s)
}

func unique(used map[string]bool, name string) string {
	ext := path.Ext(name)
	base := strings.TrimSuffix(name, ext)
	out := name
	for n := 2; used[strings.ToLower(out)]; n++ {
		out = fmt.Sprintf("%s (%d)%s", base, n, ext)
	}
	used[strings.ToLower(out)] = true
	return out
}

func mergeModes(dst *model.Fixture, src model.Fixture) {
	names := map[string]bool{}
	for _, m := range dst.Modes {
		names[strings.ToLower(m.Name)] = true
	}
	for _, m := range src.Modes {
		base := m.Name
		for n := 2; names[strings.ToLower(m.Name)]; n++ {
			m.Name = fmt.Sprintf("%s (%d)", base, n)
		}
		names[strings.ToLower(m.Name)] = true
		dst.Modes = append(dst.Modes, m)
	}
	if dst.Comment == "" {
		dst.Comment = src.Comment
	}
	if dst.BeamAngle == 0 {
		dst.BeamAngle = src.BeamAngle
	}
}

func maFileName(parts ...string) string {
	for i, p := range parts {
		p = strings.ToLower(model.FileName(p))
		parts[i] = strings.NewReplacer(" ", "_", "@", "_").Replace(p)
	}
	return strings.Join(parts, "@") + ".xml"
}

func write(f model.Fixture, target, source string, rep *model.Report) []File {
	var out []File
	title := strings.TrimSpace(f.Manufacturer + " " + f.Name)
	switch target {
	case "grandma2", "dot2":
		for _, m := range f.Modes {
			out = append(out, File{maFileName(f.Manufacturer, f.Name, m.Name), ma2.Write(f, m, rep)})
		}
	case "avolites":
		out = append(out, File{model.FileName(f.Manufacturer+"_"+f.Name) + ".d4", avolites.Write(f, source, rep)})
	case "freestyler":
		for _, m := range f.Modes {
			name := f.Name
			if len(f.Modes) > 1 {
				name = f.Name + " " + m.Name
			}
			if f.Comment == "" {
				f.Comment = "Convertido con LJ Buddy Fixture Converter desde " + source
			}
			out = append(out, File{model.FileName(f.Manufacturer+" "+name) + ".pff", freestyler.WritePackageFile(f, m, name, rep)})
		}
		if len(f.Modes) > 1 {
			rep.Warn("FreeStyler tiene un modo por archivo: se generó un .pff por cada modo.")
		}
	case "ljbuddy":
		data, err := ljbuddy.Write(f)
		if err != nil {
			rep.Warn("No se pudo generar el JSON: %v", err)
			break
		}
		out = append(out, File{model.FileName(title) + ".json", data})
	default:
		rep.Warn("Formato de destino desconocido: %s", target)
	}
	return out
}

// TargetResult is what one format will receive from a fixture built in the creator.
type TargetResult struct {
	Format   string   `json:"format"`
	Files    []string `json:"files"`
	Warnings []string `json:"warnings"`
}

// Export writes a fixture made in the creator to each target format.
func Export(f model.Fixture, targets []string) ([]File, []TargetResult) {
	f.Clean()
	var files []File
	var results []TargetResult
	used := map[string]bool{}
	for _, t := range targets {
		rep := &model.Report{}
		if len(f.Modes) == 0 {
			rep.Warn("El fixture no tiene modos.")
		}
		for _, m := range f.Modes {
			if len(m.Channels) == 0 {
				rep.Warn("El modo %q no tiene canales.", m.Name)
			}
		}
		res := TargetResult{Format: t, Warnings: []string{}}
		for _, file := range write(f, t, "LJ Buddy Fixture Creator", rep) {
			file.Name = unique(used, file.Name)
			res.Files = append(res.Files, file.Name)
			files = append(files, file)
		}
		res.Warnings = append(res.Warnings, rep.Warnings...)
		results = append(results, res)
	}
	return files, results
}

// Zip packs the converted files.
func Zip(files []File) ([]byte, error) {
	var buf bytes.Buffer
	z := zip.NewWriter(&buf)
	sorted := append([]File(nil), files...)
	sort.SliceStable(sorted, func(i, j int) bool { return sorted[i].Name < sorted[j].Name })
	for _, f := range sorted {
		w, err := z.Create(f.Name)
		if err != nil {
			return nil, err
		}
		if _, err := w.Write(f.Data); err != nil {
			return nil, err
		}
	}
	if err := z.Close(); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}
