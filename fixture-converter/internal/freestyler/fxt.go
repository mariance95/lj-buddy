// Package freestyler reads and writes FreeStyler DMX fixtures (.fxt) and fixture packages
// (.pff). The .fxt layout is undocumented; it was mapped from real library files.
package freestyler

import (
	"errors"
	"fmt"
	"path"
	"sort"
	"strconv"
	"strings"

	"github.com/mariance95/lj-buddy/fixture-converter/internal/model"
)

func decode(data []byte) string {
	if len(data) >= 3 && data[0] == 0xEF && data[1] == 0xBB && data[2] == 0xBF {
		return string(data[3:])
	}
	runes := make([]rune, len(data))
	for i, b := range data {
		runes[i] = rune(b)
	}
	return string(runes)
}

func encode(s string) []byte {
	out := make([]byte, 0, len(s))
	for _, r := range s {
		if r > 255 {
			r = '?'
		}
		out = append(out, byte(r))
	}
	return out
}

type lineReader struct {
	lines []string
	pos   int
	eof   bool
}

func (r *lineReader) next() string {
	if r.pos >= len(r.lines) {
		r.eof = true
		return ""
	}
	s := r.lines[r.pos]
	r.pos++
	return s
}

func (r *lineReader) int() int {
	v, _ := strconv.Atoi(strings.TrimSpace(r.next()))
	return v
}

type wheelEntry struct {
	value int
	image string
}

type wheel struct {
	channel int
	entries []wheelEntry
}

type macro struct {
	values []int
	image  string
}

type fxtFile struct {
	manufacturer, comment, name, image string
	channels, pan, tilt                int
	wheels                             [4]wheel // gobo 1, color 1, gobo 2, color 2
	shutter, shutterOpen, shutterClose int
	rgb                                [3]int
	names                              []string
	strobe                             [4]int
	dimmer                             int
	extra                              [8]int
	macros                             []macro
	defaults                           []int
}

func parse(data []byte) (*fxtFile, bool, error) {
	text := strings.ReplaceAll(decode(data), "\r", "")
	r := &lineReader{lines: strings.Split(text, "\n")}
	f := &fxtFile{manufacturer: strings.TrimSpace(r.next())}
	if strings.TrimSpace(r.next()) != "Comments:" {
		return nil, false, errors.New("no es un archivo .fxt de FreeStyler")
	}
	first := r.next()
	if strings.HasPrefix(first, `"`) {
		body := first[1:]
		if len(first) >= 2 && strings.HasSuffix(body, `"`) {
			f.comment = strings.TrimSuffix(body, `"`)
		} else {
			parts := []string{body}
			for !r.eof {
				l := r.next()
				if strings.HasSuffix(l, `"`) {
					parts = append(parts, strings.TrimSuffix(l, `"`))
					break
				}
				parts = append(parts, l)
			}
			f.comment = strings.TrimSpace(strings.Join(parts, "\n"))
		}
	}
	f.name = strings.TrimSpace(r.next())
	f.channels = r.int()
	if f.channels <= 0 || f.channels > 512 || r.eof {
		return nil, false, errors.New("archivo .fxt incompleto o con una cantidad de canales inválida")
	}
	f.pan, f.tilt = r.int(), r.int()
	f.image = strings.TrimSpace(r.next())
	for w := range f.wheels {
		f.wheels[w].channel = r.int()
		if f.wheels[w].channel > 0 {
			n := r.int()
			for i := 0; i < n && !r.eof; i++ {
				v := r.int()
				f.wheels[w].entries = append(f.wheels[w].entries, wheelEntry{v, strings.TrimSpace(r.next())})
			}
		}
	}
	f.shutter, f.shutterOpen, f.shutterClose = r.int(), r.int(), r.int()
	if r.int() == 1 {
		f.rgb = [3]int{r.int(), r.int(), r.int()}
	}
	for i := 0; i < f.channels; i++ {
		f.names = append(f.names, strings.TrimSpace(r.next()))
	}
	if r.eof {
		return nil, false, errors.New("archivo .fxt incompleto: faltan nombres de canales")
	}
	for i := range f.strobe {
		f.strobe[i] = r.int()
	}
	f.dimmer = r.int()
	for i := range f.extra {
		f.extra[i] = r.int()
	}
	if strings.TrimSpace(r.next()) != "Macros" {
		return f, true, nil
	}
	count := r.int() - 2
	for i := 0; i < count && !r.eof; i++ {
		m := macro{values: make([]int, f.channels)}
		for c := range m.values {
			v, err := strconv.Atoi(strings.TrimSpace(r.next()))
			if err != nil {
				v = -1
			}
			m.values[c] = v
		}
		m.image = strings.TrimSpace(r.next())
		f.macros = append(f.macros, m)
	}
	for i := 0; i < 23; i++ {
		r.next()
	}
	for i := 0; i < f.channels && !r.eof; i++ {
		f.defaults = append(f.defaults, r.int())
	}
	return f, r.eof, nil
}

func stem(file string) string {
	file = strings.ReplaceAll(file, `\`, "/")
	return strings.TrimSpace(strings.TrimSuffix(path.Base(file), path.Ext(file)))
}

// Read converts a .fxt into the neutral model.
func Read(data []byte, rep *model.Report) (model.Fixture, error) {
	f, partial, err := parse(data)
	if err != nil {
		return model.Fixture{}, err
	}
	if partial {
		rep.Warn("El .fxt no trae valores por defecto de los canales; se usa 0.")
	}
	chans := make([]*model.Channel, f.channels+1)
	guess := make([]model.Attr, f.channels+1)
	for i, n := range f.names {
		guess[i+1], _ = model.GuessAttr(n)
	}
	assign := func(ch int, attr model.Attr, index int) *model.Channel {
		if ch < 1 || ch > f.channels {
			return nil
		}
		if chans[ch] != nil {
			if chans[ch].Attr == attr && chans[ch].Index == index {
				return chans[ch]
			}
			return nil
		}
		g := guess[ch]
		if attr == model.Shutter && g == model.Dimmer {
			return nil
		}
		if g != attr && g != model.Generic && g != model.Control {
			if !(attr.IsWheel() && g.IsWheel()) {
				rep.Warn("El canal %d se llama %q pero el archivo lo marca como %s; se usa el nombre.", ch, f.names[ch-1], attr.Label(index))
				return nil
			}
		}
		chans[ch] = &model.Channel{Name: f.names[ch-1], Attr: attr, Index: index, Offsets: []int{ch}}
		return chans[ch]
	}
	assign(f.pan, model.Pan, 0)
	assign(f.tilt, model.Tilt, 0)
	wheelAttrs := [4]struct {
		attr  model.Attr
		index int
	}{{model.GoboWheel, 1}, {model.ColorWheel, 1}, {model.GoboWheel, 2}, {model.ColorWheel, 2}}
	for w, wh := range f.wheels {
		c := assign(wh.channel, wheelAttrs[w].attr, wheelAttrs[w].index)
		if c == nil {
			continue
		}
		entries := append([]wheelEntry(nil), wh.entries...)
		sort.SliceStable(entries, func(i, j int) bool { return entries[i].value < entries[j].value })
		for i, e := range entries {
			to := 255
			if i+1 < len(entries) {
				to = entries[i+1].value - 1
			}
			name := stem(e.image)
			r := model.Range{From: e.value, To: to, Name: name, Kind: model.GuessRangeKind(name, true), Image: e.image}
			if c.Attr == model.ColorWheel {
				r.Color = model.GuessColor(name)
			}
			c.Ranges = append(c.Ranges, r)
		}
	}
	if c := assign(f.shutter, model.Shutter, 0); c != nil && c.Attr == model.Shutter && f.shutterOpen != f.shutterClose {
		c.Ranges = append(c.Ranges,
			model.Range{From: f.shutterClose, To: f.shutterClose, Name: "Closed", Kind: model.RangeClosed},
			model.Range{From: f.shutterOpen, To: f.shutterOpen, Name: "Open", Kind: model.RangeOpen})
	}
	assign(f.rgb[0], model.Red, 0)
	assign(f.rgb[1], model.Green, 0)
	assign(f.rgb[2], model.Blue, 0)
	if c := assign(f.strobe[0], model.Shutter, 0); c != nil && f.strobe[1] != f.strobe[3] {
		c.Ranges = append(c.Ranges, model.Range{From: min(f.strobe[1], f.strobe[3]), To: max(f.strobe[1], f.strobe[3]), Name: "Strobe", Kind: model.RangeStrobe})
	}
	assign(f.dimmer, model.Dimmer, 0)
	assign(f.extra[1], model.Focus, 0)
	assign(f.extra[2], model.Zoom, 0)
	assign(f.extra[5], model.GoboRotation, 1)
	assign(f.extra[6], model.GoboRotation, 2)
	assign(f.extra[7], model.PrismRotation, 1)

	var fine []int
	for ch := 1; ch <= f.channels; ch++ {
		if chans[ch] != nil {
			continue
		}
		name := f.names[ch-1]
		if model.IsFineName(name) {
			fine = append(fine, ch)
			continue
		}
		attr, index := model.GuessAttr(name)
		if attr.Indexed() {
			for taken(chans, attr, index) {
				index++
			}
		}
		chans[ch] = &model.Channel{Name: name, Attr: attr, Index: index, Offsets: []int{ch}}
	}
	for _, ch := range fine {
		name := f.names[ch-1]
		attr, _ := model.GuessAttr(name)
		var coarse *model.Channel
		for _, structural := range []int{f.pan, f.tilt} {
			if c := chans[max(0, min(structural, f.channels))]; c != nil && c.Attr == attr && len(c.Offsets) == 1 && c.Coarse() < ch {
				coarse = c
			}
		}
		for back := ch - 1; back >= 1 && coarse == nil; back-- {
			if c := chans[back]; c != nil && len(c.Offsets) == 1 && (c.Attr == attr || attr == model.Generic) && c.Coarse() < ch {
				coarse = c
				break
			}
		}
		if coarse != nil {
			coarse.Offsets = append(coarse.Offsets, ch)
			continue
		}
		chans[ch] = &model.Channel{Name: name, Attr: model.Generic, Offsets: []int{ch}}
	}
	for _, m := range f.macros {
		set := -1
		for c, v := range m.values {
			if v >= 0 {
				if set >= 0 {
					set = -2
					break
				}
				set = c
			}
		}
		if set < 0 {
			if set == -2 {
				rep.Warn("Las macros de FreeStyler que mueven varios canales a la vez no tienen equivalente y se omitieron.")
			}
			continue
		}
		if c := chans[set+1]; c != nil {
			v := m.values[set]
			name := stem(m.image)
			c.Ranges = append(c.Ranges, model.Range{From: v, To: v, Name: name, Kind: model.GuessRangeKind(name, false), Image: m.image})
		}
	}
	mode := model.Mode{Name: fmt.Sprintf("%d ch", f.channels)}
	for ch := 1; ch <= f.channels; ch++ {
		c := chans[ch]
		if c == nil || c.Coarse() != ch {
			continue
		}
		if ch-1 < len(f.defaults) {
			c.Default = f.defaults[ch-1]
		}
		mode.Channels = append(mode.Channels, *c)
	}
	inferCells(&mode)
	fx := model.Fixture{
		Manufacturer: f.manufacturer, Name: f.name, Comment: f.comment, Kind: kindOf(f), Modes: []model.Mode{mode},
	}
	fx.Clean()
	return fx, nil
}

// inferCells turns repeated color channels (Red, Green, Blue, Red, Green, Blue...) into
// cells, since FreeStyler has no notion of pixels.
func inferCells(m *model.Mode) {
	count := map[model.Attr]int{}
	for _, c := range m.Channels {
		if c.Attr.IsColorMix() {
			count[c.Attr]++
		}
	}
	n := 0
	for _, k := range count {
		if n == 0 {
			n = k
		}
		if k != n {
			return
		}
	}
	if n < 2 || len(count) < 2 {
		return
	}
	seen := map[model.Attr]int{}
	for i := range m.Channels {
		c := &m.Channels[i]
		if !c.Attr.IsColorMix() {
			continue
		}
		seen[c.Attr]++
		c.Cell = seen[c.Attr]
		if suffix := fmt.Sprintf(" %d", c.Cell); !strings.HasSuffix(c.Name, suffix) {
			c.Name += suffix
		}
	}
}

func taken(chans []*model.Channel, attr model.Attr, index int) bool {
	for _, c := range chans {
		if c != nil && c.Attr == attr && c.Index == index {
			return true
		}
	}
	return false
}

func kindOf(f *fxtFile) model.Kind {
	text := strings.ToLower(f.manufacturer + " " + f.name)
	switch {
	case f.pan > 0 && strings.Contains(text, "scan"):
		return model.KindScanner
	case f.pan > 0:
		return model.KindMovingHead
	case strings.Contains(text, "laser"):
		return model.KindLaser
	case strings.Contains(text, "strobe"):
		return model.KindStrobe
	case f.rgb[0] > 0:
		return model.KindLED
	}
	return model.KindOther
}

// ReadPackageFixture reads the .fxt inside a .pff.
func ReadPackageFixture(data []byte, rep *model.Report) (model.Fixture, error) {
	entries, err := ReadPackage(data)
	if err != nil {
		return model.Fixture{}, err
	}
	for _, e := range entries {
		if strings.EqualFold(path.Ext(e.Name), ".fxt") {
			return Read(e.Data, rep)
		}
	}
	return model.Fixture{}, errors.New("el paquete .pff no contiene ningún .fxt")
}
