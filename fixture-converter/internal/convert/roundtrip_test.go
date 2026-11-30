package convert

import (
	"fmt"
	"math/rand"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"testing"

	"github.com/mariance95/lj-buddy/fixture-converter/internal/model"
)

var core = map[model.Attr]bool{
	model.Dimmer: true, model.Pan: true, model.Tilt: true, model.Red: true, model.Green: true, model.Blue: true,
	model.White: true, model.Amber: true, model.UV: true, model.Cyan: true, model.Magenta: true, model.Yellow: true,
	model.ColorWheel: true, model.GoboWheel: true, model.Zoom: true, model.Focus: true, model.Shutter: true,
}

// maCapacity is how many channels of one attribute an MA2 module can hold (DIM and DIM2...).
func maCapacity(a model.Attr) int {
	switch a {
	case model.Dimmer, model.Shutter, model.Pan, model.Tilt:
		return 2
	}
	return 1
}

func layout(m model.Mode, target string) map[int]string {
	out := map[int]string{}
	type key struct {
		attr        model.Attr
		index, cell int
	}
	seen := map[key]int{}
	for _, c := range m.Channels {
		if !core[c.Attr] {
			continue
		}
		k := key{c.Attr, c.Index, c.Cell}
		seen[k]++
		if target == "grandma2" && seen[k] > maCapacity(c.Attr) {
			continue
		}
		key := fmt.Sprintf("%s%d bits=%d", c.Attr, c.Index, min(c.Bits(), 16))
		if c.Attr.IsWheel() {
			slots := 0
			for _, r := range c.Ranges {
				if r.Kind == model.RangeSlot || r.Kind == model.RangeOpen {
					slots++
				}
			}
			if target != "freestyler" {
				key += fmt.Sprintf(" slots=%d", slots)
			}
		}
		out[c.Coarse()] = key
	}
	return out
}

func roundTrip(t *testing.T, inputs []Input) {
	t.Helper()
	for _, target := range []string{"ljbuddy", "avolites", "grandma2", "freestyler"} {
		first := Run(inputs, "ljbuddy")
		for _, it := range first.Items {
			if it.Error != "" {
				t.Errorf("%s: %s", it.Source, it.Error)
			}
		}
		for _, src := range first.Files {
			orig, err := readBack(src, "ljbuddy")
			if err != nil {
				t.Fatalf("%s: %v", src.Name, err)
			}
			out := Run([]Input{{Name: src.Name, Data: src.Data}}, target)
			var modes []model.Mode
			for _, f := range out.Files {
				back, err := readBack(f, target)
				if err != nil {
					t.Errorf("%s → %s: no se puede volver a leer %s: %v", src.Name, target, f.Name, err)
					continue
				}
				modes = append(modes, back.Modes...)
			}
			if len(modes) != len(orig.Modes) {
				t.Errorf("%s → %s: %d modos, se esperaban %d", src.Name, target, len(modes), len(orig.Modes))
				continue
			}
			for i, m := range orig.Modes {
				got := modes[i]
				if got.Footprint() != m.Footprint() {
					t.Errorf("%s → %s [%s]: %d canales, se esperaban %d", src.Name, target, m.Name, got.Footprint(), m.Footprint())
				}
				want, have := layout(m, target), layout(got, target)
				for off, w := range want {
					if have[off] != w {
						t.Errorf("%s → %s [%s] canal %d: %q, se esperaba %q", src.Name, target, m.Name, off, have[off], w)
					}
				}
				if (got.Cells() > 0) != (m.Cells() > 0) && target != "freestyler" {
					t.Errorf("%s → %s [%s]: celdas %d, se esperaban %d", src.Name, target, m.Name, got.Cells(), m.Cells())
				}
			}
		}
	}
}

func readBack(f File, target string) (model.Fixture, error) {
	name := f.Name
	if target == "grandma2" && !strings.HasSuffix(name, ".xml") {
		name += ".xml"
	}
	rep := &model.Report{}
	fx, _, err := read(Input{Name: name, Data: f.Data}, rep)
	return fx, err
}

func TestSynthetic(t *testing.T) {
	f := model.Fixture{Manufacturer: "Test", Name: "Spot", Kind: model.KindMovingHead, Modes: []model.Mode{{
		Name: "16ch",
		Channels: []model.Channel{
			{Attr: model.Pan, Offsets: []int{1, 2}, Default: 128},
			{Attr: model.Tilt, Offsets: []int{3, 4}, Default: 128},
			{Attr: model.ColorWheel, Index: 1, Offsets: []int{5}, Ranges: []model.Range{
				{From: 0, To: 9, Name: "Open", Kind: model.RangeSlot}, {From: 10, To: 19, Name: "Red", Kind: model.RangeSlot, Color: "#ff0000"},
				{From: 20, To: 29, Name: "Blue", Kind: model.RangeSlot}, {From: 128, To: 255, Name: "Rainbow", Kind: model.RangeSpin}}},
			{Attr: model.GoboWheel, Index: 1, Offsets: []int{6}, Ranges: []model.Range{
				{From: 0, To: 7, Name: "Open", Kind: model.RangeSlot}, {From: 8, To: 15, Name: "Dots", Kind: model.RangeSlot}}},
			{Attr: model.Shutter, Offsets: []int{7}, Default: 255, Ranges: []model.Range{
				{From: 0, To: 0, Name: "Closed", Kind: model.RangeClosed}, {From: 10, To: 200, Name: "Strobe", Kind: model.RangeStrobe},
				{From: 255, To: 255, Name: "Open", Kind: model.RangeOpen}}},
			{Attr: model.Dimmer, Offsets: []int{8}},
			{Attr: model.Red, Cell: 1, Offsets: []int{9}}, {Attr: model.Green, Cell: 1, Offsets: []int{10}}, {Attr: model.Blue, Cell: 1, Offsets: []int{11}},
			{Attr: model.Red, Cell: 2, Offsets: []int{12}}, {Attr: model.Green, Cell: 2, Offsets: []int{13}}, {Attr: model.Blue, Cell: 2, Offsets: []int{14}},
			{Attr: model.Zoom, Offsets: []int{15}},
			{Attr: model.Generic, Name: "Special", Offsets: []int{16}},
		},
	}}}
	f.Clean()
	data := mustJSON(t, f)
	roundTrip(t, []Input{{Name: "test.json", Data: data}})
}

func mustJSON(t *testing.T, f model.Fixture) []byte {
	files := write(f, "ljbuddy", "test", &model.Report{})
	if len(files) != 1 {
		t.Fatal("no se generó el JSON")
	}
	return files[0].Data
}

func collect(t *testing.T, dir string, exts []string, limit int) []Input {
	var paths []string
	filepath.WalkDir(dir, func(p string, d os.DirEntry, err error) error {
		if err == nil && !d.IsDir() {
			for _, e := range exts {
				if strings.EqualFold(filepath.Ext(p), e) {
					paths = append(paths, p)
				}
			}
		}
		return nil
	})
	sort.Strings(paths)
	if limit > 0 && len(paths) > limit {
		rand.New(rand.NewSource(1)).Shuffle(len(paths), func(i, j int) { paths[i], paths[j] = paths[j], paths[i] })
		paths = paths[:limit]
	}
	var out []Input
	for _, p := range paths {
		data, err := os.ReadFile(p)
		if err != nil {
			t.Fatal(err)
		}
		out = append(out, Input{Name: p, Data: data})
	}
	return out
}

// FIXTURE_SAMPLES points to a folder with real .pff/.fxt/.d4 files.
func TestSamples(t *testing.T) {
	dir := os.Getenv("FIXTURE_SAMPLES")
	if dir == "" {
		t.Skip("FIXTURE_SAMPLES no está definido")
	}
	for _, in := range collect(t, dir, []string{".pff", ".fxt", ".d4", ".xml"}, 0) {
		t.Run(filepath.Base(in.Name), func(t *testing.T) { roundTrip(t, []Input{in}) })
	}
}

// MA_LIBRARY points to a grandMA2 or dot2 library folder (.xmlp files).
func TestMALibrary(t *testing.T) {
	dir := os.Getenv("MA_LIBRARY")
	if dir == "" {
		t.Skip("MA_LIBRARY no está definido")
	}
	for _, in := range collect(t, dir, []string{".xmlp", ".xml"}, 300) {
		t.Run(filepath.Base(in.Name), func(t *testing.T) { roundTrip(t, []Input{in}) })
	}
}
