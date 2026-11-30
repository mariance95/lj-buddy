// Package avolites reads and writes Avolites Titan personalities (.d4).
package avolites

import (
	"bytes"
	"encoding/xml"
	"errors"
	"fmt"
	"strconv"
	"strings"

	"github.com/mariance95/lj-buddy/fixture-converter/internal/model"
)

type fixtureXML struct {
	Name       string         `xml:"Name,attr"`
	ShortName  string         `xml:"ShortName,attr"`
	Company    string         `xml:"Company,attr"`
	Attributes []attributeXML `xml:"Control>Attribute"`
	Modes      []modeXML      `xml:"Mode"`
}

type attributeXML struct {
	ID         string         `xml:"ID,attr"`
	Name       string         `xml:"Name,attr"`
	Group      string         `xml:"Group,attr"`
	Size       string         `xml:"Size,attr"`
	Locate     locateXML      `xml:"Locate"`
	Conditions []conditionXML `xml:"Condition"`
	Functions  []functionXML  `xml:"Function"`
}

type locateXML struct {
	Locate  string `xml:"Locate,attr"`
	PowerOn string `xml:"PowerOn,attr"`
}

type conditionXML struct {
	ID string `xml:"ID,attr"`
}

type functionXML struct {
	ID            string `xml:"ID,attr"`
	Name          string `xml:"Name,attr"`
	Display       string `xml:"Display,attr"`
	DMX           string `xml:"Dmx,attr"`
	WheelPosition string `xml:"WheelPosition,attr"`
	Colour        string `xml:"Colour,attr"`
}

type modeXML struct {
	Name    string       `xml:"Name,attr"`
	Hidden  string       `xml:"Hidden,attr"`
	Lens    lensXML      `xml:"Physical>Lens"`
	Weight  weightXML    `xml:"Physical>Weight"`
	Focus   focusXML     `xml:"Physical>Focus"`
	Include []includeXML `xml:"Include>Attribute"`
	Master  []includeXML `xml:"Cells>Master>Attribute"`
	Cells   []cellXML    `xml:"Cells>Cell"`
}

type lensXML struct {
	Degrees string `xml:"Degrees,attr"`
}

type weightXML struct {
	Kg string `xml:"Kg,attr"`
}

type focusXML struct {
	Type    string `xml:"Type,attr"`
	PanMax  string `xml:"PanMax,attr"`
	TiltMax string `xml:"TiltMax,attr"`
}

type includeXML struct {
	ID            string `xml:"ID,attr"`
	ChannelOffset string `xml:"ChannelOffset,attr"`
	Wheel         string `xml:"Wheel,attr"`
}

type cellXML struct {
	Name          string `xml:"Name,attr"`
	ChannelOffset string `xml:"ChannelOffset,attr"`
	ModeLink      string `xml:"ModeLink,attr"`
}

var exactIDs = map[string]struct {
	attr  model.Attr
	index int
}{
	"pan": {model.Pan, 0}, "tilt": {model.Tilt, 0},
	"p/t_speed": {model.PanTiltSpeed, 0}, "pt_speed": {model.PanTiltSpeed, 0}, "p/t_time": {model.PanTiltSpeed, 0},
	"colour1": {model.ColorWheel, 1}, "colour2": {model.ColorWheel, 2}, "colour3": {model.ColorWheel, 3},
	"colour11": {model.ColorWheel, 1}, "colour21": {model.ColorWheel, 2}, "colour31": {model.ColorWheel, 3},
	"gobo1": {model.GoboWheel, 1}, "gobo2": {model.GoboWheel, 2}, "gobo3": {model.GoboWheel, 3},
	"gobo1rot": {model.GoboRotation, 1}, "gobo2rot": {model.GoboRotation, 2}, "gobo3rot": {model.GoboRotation, 3},
	"gobo1_rot": {model.GoboRotation, 1}, "gobo2_rot": {model.GoboRotation, 2},
	"prism": {model.Prism, 1}, "prism_1": {model.Prism, 1}, "prism1": {model.Prism, 1}, "prism_2": {model.Prism, 2}, "prism2": {model.Prism, 2},
	"prism_rot": {model.PrismRotation, 1}, "prism_1_rot": {model.PrismRotation, 1}, "prismrot": {model.PrismRotation, 1}, "prism_2_rot": {model.PrismRotation, 2},
	"cto": {model.CTO, 0}, "ctb": {model.CTO, 0}, "ctc": {model.CTO, 0},
	"led_col_macro": {model.ColorMacro, 0}, "wash_col_macro": {model.ColorMacro, 0}, "colour_macro": {model.ColorMacro, 0},
	"auto": {model.Effect, 0}, "effects": {model.Effect, 0}, "effect": {model.Effect, 0},
	"auto_spd": {model.EffectSpeed, 0}, "effect_speed": {model.EffectSpeed, 0}, "fx_speed": {model.EffectSpeed, 0},
	"lamp": {model.Lamp, 0}, "reset": {model.Reset, 0}, "control": {model.Control, 0}, "function": {model.Control, 0},
	"zoom": {model.Zoom, 0}, "focus": {model.Focus, 0}, "iris": {model.Iris, 0}, "frost": {model.Frost, 0},
	"hue": {model.Hue, 0}, "saturation": {model.Saturation, 0},
}

func attrOf(id, name string, group string) (model.Attr, int) {
	key := strings.ToLower(strings.TrimSpace(id))
	if a, ok := exactIDs[key]; ok {
		return a.attr, a.index
	}
	suffix := key
	if i := strings.LastIndex(key, "_"); i >= 0 {
		suffix = key[i+1:]
	}
	switch suffix {
	case "dimmer", "master":
		if group == "I" {
			return model.Dimmer, 0
		}
	case "shutter", "strobe":
		return model.Shutter, 0
	case "red":
		return model.Red, 0
	case "green":
		return model.Green, 0
	case "blue":
		return model.Blue, 0
	case "white":
		return model.White, 0
	case "amber":
		return model.Amber, 0
	case "uv":
		return model.UV, 0
	case "lime":
		return model.Lime, 0
	case "cyan":
		return model.Cyan, 0
	case "magenta":
		return model.Magenta, 0
	case "yellow":
		return model.Yellow, 0
	}
	attr, index := model.GuessAttr(name)
	if attr == model.Generic {
		attr, index = model.GuessAttr(strings.ReplaceAll(id, "_", " "))
	}
	return attr, index
}

func parseDMX(s string) (lo, hi int, reversed bool) {
	a, b, _ := strings.Cut(s, "~")
	lo, _ = strconv.Atoi(strings.TrimSpace(a))
	hi, _ = strconv.Atoi(strings.TrimSpace(b))
	if lo > hi {
		return hi, lo, true
	}
	return lo, hi, false
}

func parseColour(s string) string {
	parts := strings.Split(s, ",")
	if len(parts) != 3 {
		return ""
	}
	var v [3]int
	for i, p := range parts {
		v[i], _ = strconv.Atoi(strings.TrimSpace(p))
	}
	if v == [3]int{0, 0, 0} {
		return ""
	}
	return model.Hex(v[0], v[1], v[2])
}

func parseOffsets(s string) []int {
	var out []int
	for _, p := range strings.Split(s, ",") {
		if n, err := strconv.Atoi(strings.TrimSpace(p)); err == nil && n > 0 {
			out = append(out, n)
		}
	}
	return out
}

// activeFunctions keeps the first conditional set (usually "Fixed") when the attribute has
// several alternative function lists.
func activeFunctions(a attributeXML) []functionXML {
	if len(a.Conditions) == 0 {
		return a.Functions
	}
	keep := map[string]bool{}
	for _, id := range strings.Split(a.Conditions[0].ID, ",") {
		keep[strings.TrimSpace(id)] = true
	}
	var out []functionXML
	for _, f := range a.Functions {
		if keep[f.ID] {
			out = append(out, f)
		}
	}
	return out
}

func buildChannel(a attributeXML, offsets []int, cell int) model.Channel {
	attr, index := attrOf(a.ID, a.Name, a.Group)
	name := strings.TrimSpace(a.Name)
	if name == "" {
		name = a.ID
	}
	c := model.Channel{Name: name, Attr: attr, Index: index, Cell: cell, Offsets: offsets}
	fns := activeFunctions(a)
	size, _ := strconv.Atoi(a.Size)
	for _, fn := range fns {
		if _, hi, _ := parseDMX(fn.DMX); hi > 255 {
			size = max(size, 2)
		}
	}
	shift := 8 * (max(size, 1) - 1)
	positioned := false
	for _, fn := range fns {
		positioned = positioned || fn.WheelPosition != ""
	}
	if len(fns) == 1 && attr.IsColorMix() {
		if _, _, rev := parseDMX(fns[0].DMX); rev {
			switch attr {
			case model.Red:
				c.Attr = model.Cyan
			case model.Green:
				c.Attr = model.Magenta
			case model.Blue:
				c.Attr = model.Yellow
			}
		}
	}
	for _, fn := range fns {
		lo, hi, _ := parseDMX(fn.DMX)
		lo, hi = lo>>shift, hi>>shift
		r := model.Range{From: lo, To: hi, Name: strings.TrimSpace(fn.Name)}
		proportional := strings.Contains(fn.Display, "%")
		switch {
		case fn.WheelPosition != "" && attr.IsWheel():
			r.Kind = model.RangeSlot
		case fn.WheelPosition != "" && proportional:
			r.Kind = model.RangeIndex
		case proportional && strings.Contains(strings.ToLower(fn.Name), "strobe"):
			r.Kind = model.RangeStrobe
		case proportional:
			r.Kind = model.GuessRangeKind(r.Name, false)
			if r.Kind == model.RangeOther {
				r.Kind = model.RangeProportional
			}
		default:
			r.Kind = model.GuessRangeKind(r.Name, attr.IsWheel() && !positioned)
		}
		if attr == model.ColorWheel || r.Kind == model.RangeSlot && attr != model.GoboWheel {
			r.Color = parseColour(fn.Colour)
			if r.Color == "" && attr == model.ColorWheel {
				r.Color = model.GuessColor(r.Name)
			}
		}
		c.Ranges = append(c.Ranges, r)
	}
	if len(c.Ranges) == 1 && c.Ranges[0].From == 0 && c.Ranges[0].To == 255 && c.Ranges[0].Kind == model.RangeProportional {
		c.Ranges = nil
	}
	c.Default = defaultValue(a, fns, shift)
	return c
}

func defaultValue(a attributeXML, fns []functionXML, shift int) int {
	loc := a.Locate.PowerOn
	if loc == "" {
		loc = a.Locate.Locate
	}
	idStr, pctStr, hasPct := strings.Cut(loc, ":")
	for _, fn := range fns {
		if fn.ID != strings.TrimSpace(idStr) {
			continue
		}
		lo, hi, rev := parseDMX(fn.DMX)
		if !hasPct {
			return lo >> shift
		}
		p, _ := strconv.ParseFloat(pctStr, 64)
		if rev {
			p = 100 - p
		}
		return int(float64(lo)+(float64(hi-lo))*p/100+0.5) >> shift
	}
	return 0
}

// Read converts a personality with all its visible modes.
func Read(data []byte, rep *model.Report) (model.Fixture, error) {
	data = bytes.TrimPrefix(data, []byte("\xEF\xBB\xBF"))
	var fx fixtureXML
	if err := xml.Unmarshal(data, &fx); err != nil {
		return model.Fixture{}, fmt.Errorf("XML de Avolites inválido: %w", err)
	}
	if fx.Name == "" || len(fx.Modes) == 0 {
		return model.Fixture{}, errors.New("el archivo no contiene una personality de Avolites")
	}
	attrs := map[string]attributeXML{}
	for _, a := range fx.Attributes {
		attrs[a.ID] = a
	}
	modes := map[string]modeXML{}
	for _, m := range fx.Modes {
		modes[m.Name] = m
	}
	f := model.Fixture{Manufacturer: fx.Company, Name: fx.Name, ShortName: fx.ShortName, Kind: model.KindOther}
	missing := map[string]bool{}
	add := func(mode *model.Mode, inc includeXML, base, cell int) {
		offs := parseOffsets(inc.ChannelOffset)
		if len(offs) == 0 {
			return
		}
		for i := range offs {
			offs[i] += base - 1
		}
		a, ok := attrs[inc.ID]
		if !ok {
			missing[inc.ID] = true
			a = attributeXML{ID: inc.ID, Name: inc.ID}
		}
		mode.Channels = append(mode.Channels, buildChannel(a, offs, cell))
	}
	for _, m := range fx.Modes {
		if strings.EqualFold(m.Hidden, "true") {
			continue
		}
		mode := model.Mode{Name: m.Name}
		for _, inc := range m.Include {
			add(&mode, inc, 1, 0)
		}
		for _, inc := range m.Master {
			add(&mode, inc, 1, 0)
		}
		for i, cell := range m.Cells {
			link, ok := modes[cell.ModeLink]
			if !ok {
				rep.Warn("La celda %q apunta al modo %q, que no existe.", cell.Name, cell.ModeLink)
				continue
			}
			base := parseOffsets(cell.ChannelOffset)
			if len(base) == 0 {
				continue
			}
			for _, inc := range link.Include {
				add(&mode, inc, base[0], i+1)
			}
		}
		for i := range mode.Channels {
			if c := &mode.Channels[i]; c.Cell > 0 && !strings.HasSuffix(c.Name, " "+strconv.Itoa(c.Cell)) {
				c.Name = fmt.Sprintf("%s %d", c.Name, c.Cell)
			}
		}
		if len(mode.Channels) == 0 {
			continue
		}
		if f.Kind == model.KindOther {
			switch m.Focus.Type {
			case "Head":
				f.Kind = model.KindMovingHead
			case "Mirror":
				f.Kind = model.KindScanner
			}
			f.BeamAngle, _ = strconv.ParseFloat(m.Lens.Degrees, 64)
			f.WeightKg, _ = strconv.ParseFloat(m.Weight.Kg, 64)
			f.PanDegrees, _ = strconv.ParseFloat(m.Focus.PanMax, 64)
			f.TiltDegrees, _ = strconv.ParseFloat(m.Focus.TiltMax, 64)
		}
		f.Modes = append(f.Modes, mode)
	}
	for id := range missing {
		rep.Warn("El atributo %q se usa en un modo pero no está definido; queda como canal genérico.", id)
	}
	if len(f.Modes) == 0 {
		return model.Fixture{}, errors.New("la personality no tiene modos con canales")
	}
	if f.Kind == model.KindOther {
		for _, m := range f.Modes {
			for _, c := range m.Channels {
				if c.Attr == model.Red {
					f.Kind = model.KindLED
				}
			}
		}
	}
	f.Clean()
	return f, nil
}
