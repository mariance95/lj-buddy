package ma2

import (
	"fmt"
	"sort"
	"strconv"
	"strings"

	"github.com/mariance95/lj-buddy/fixture-converter/internal/model"
)

type maAttr struct{ attribute, feature, preset string }

func attrFor(c model.Channel) maAttr {
	color := func(a string) maAttr { return maAttr{a, "COLORRGB", "COLOR"} }
	idx := strconv.Itoa(max(1, c.Index))
	switch c.Attr {
	case model.Dimmer:
		return maAttr{"DIM", "DIMMER", "DIMMER"}
	case model.Shutter:
		return maAttr{"SHUTTER", "SHUTTER", "BEAM"}
	case model.Pan:
		return maAttr{"PAN", "POSITION", "POSITION"}
	case model.Tilt:
		return maAttr{"TILT", "POSITION", "POSITION"}
	case model.PanTiltSpeed:
		return maAttr{"POSITIONMSPEED", "MSPEED", "CONTROL"}
	case model.Red, model.Cyan:
		return color("COLORRGB1")
	case model.Green, model.Magenta:
		return color("COLORRGB2")
	case model.Blue, model.Yellow:
		return color("COLORRGB3")
	case model.Amber:
		return color("COLORRGB4")
	case model.White:
		return color("COLORRGB5")
	case model.WarmWhite:
		return color("COLORRGB6")
	case model.CoolWhite:
		return color("COLORRGB7")
	case model.UV:
		return color("COLORRGB15")
	case model.Lime:
		return color("COLORRGB19")
	case model.CTO:
		return maAttr{"CTO", "CTC", "COLOR"}
	case model.ColorWheel:
		return maAttr{"COLOR" + idx, "COLOR" + idx, "COLOR"}
	case model.ColorMacro:
		return maAttr{"COLORMIXER", "COLORMIX", "COLOR"}
	case model.Hue:
		return maAttr{"HUE", "COLORHSBC", "COLOR"}
	case model.Saturation:
		return maAttr{"SATURATION", "COLORHSBC", "COLOR"}
	case model.GoboWheel:
		return maAttr{"GOBO" + idx, "GOBO" + idx, "GOBO"}
	case model.GoboRotation:
		return maAttr{"GOBO" + idx + "_POS", "GOBO" + idx, "GOBO"}
	case model.Prism:
		if c.Index > 1 {
			return maAttr{"EFFECTWHEEL" + idx, "EFFECT", "BEAM"}
		}
		return maAttr{"EFFECTWHEEL", "EFFECT", "BEAM"}
	case model.PrismRotation:
		if c.Index > 1 {
			return maAttr{"EFFECTINDEXROTATE" + idx, "EFFECT", "BEAM"}
		}
		return maAttr{"EFFECTINDEXROTATE", "EFFECT", "BEAM"}
	case model.Zoom:
		return maAttr{"ZOOM", "FOCUS", "FOCUS"}
	case model.Focus:
		return maAttr{"FOCUS", "FOCUS", "FOCUS"}
	case model.Iris:
		return maAttr{"IRIS", "BEAM1", "BEAM"}
	case model.Frost:
		return maAttr{"FROST", "BEAM1", "BEAM"}
	case model.Effect:
		return maAttr{"EFFECTMACROS", "EFFECTMACROS", "BEAM"}
	case model.EffectSpeed:
		return maAttr{"EFFECTMACRORATE", "EFFECTMACROS", "BEAM"}
	case model.Lamp:
		return maAttr{"LAMPCONTROL", "LAMP", "CONTROL"}
	case model.Reset:
		return maAttr{"FIXTUREGLOBALRESET", "RESET", "CONTROL"}
	}
	return maAttr{"DUMMY", "CONTROL", "CONTROL"}
}

var dummy = maAttr{"DUMMY", "CONTROL", "CONTROL"}

var escaper = strings.NewReplacer("&", "&amp;", "<", "&lt;", ">", "&gt;", `"`, "&quot;", "\r", "", "\n", "&#xA;", "\t", " ")

func esc(s string) string { return escaper.Replace(s) }

func pct(v float64) string {
	return strconv.FormatFloat(v, 'f', -1, 64)
}

func percent(dmx int) string {
	return pct(float64(int(float64(dmx)*100000/256+0.5)) / 1000)
}

type xmlWriter struct {
	strings.Builder
	depth int
}

func (w *xmlWriter) line(s string, args ...any) {
	w.WriteString(strings.Repeat("\t", w.depth))
	fmt.Fprintf(w, s, args...)
	w.WriteString("\r\n")
}

type wheelDef struct {
	attr  maAttr
	slots []model.Range
}

type moduleDef struct {
	name     string
	channels []model.Channel
	base     int
	cells    []int
}

func classOf(f model.Fixture) (class, beam string) {
	switch f.Kind {
	case model.KindMovingHead:
		return "Headmover", "Spot"
	case model.KindScanner:
		return "Mirror", "Spot"
	case model.KindEffect, model.KindLaser:
		return "LED", "Effect"
	case model.KindDimmer:
		return "Conventional", "Wash"
	}
	return "LED", "Wash"
}

// template returns a signature of a cell's channel layout relative to its first channel.
func template(chs []model.Channel) (string, int) {
	base := 1 << 30
	for _, c := range chs {
		base = min(base, c.Coarse())
	}
	var parts []string
	for _, c := range chs {
		rel := make([]string, len(c.Offsets))
		for i, o := range c.Offsets {
			rel[i] = strconv.Itoa(o - base)
		}
		parts = append(parts, fmt.Sprintf("%s/%d/%s", c.Attr, c.Index, strings.Join(rel, ",")))
	}
	return strings.Join(parts, ";"), base
}

// Write produces one MA fixture type file for one mode.
func Write(f model.Fixture, m model.Mode, rep *model.Report) []byte {
	m.Sort()
	byCell := map[int][]model.Channel{}
	for _, c := range m.Channels {
		if len(c.Offsets) > 2 {
			rep.Warn("MA2 admite hasta 16 bits por canal: %q (%d bits) pierde el byte más fino.", c.Name, c.Bits())
		}
		byCell[c.Cell] = append(byCell[c.Cell], c)
	}
	modules := []*moduleDef{{name: "Main Module", channels: byCell[0], base: 1}}
	var cells []int
	for k := range byCell {
		if k > 0 {
			cells = append(cells, k)
		}
	}
	sort.Ints(cells)
	sigs := map[string]*moduleDef{}
	for _, k := range cells {
		sig, base := template(byCell[k])
		md := sigs[sig]
		if md == nil {
			md = &moduleDef{name: fmt.Sprintf("Cell %d", len(sigs)+1), channels: byCell[k], base: base}
			sigs[sig] = md
			modules = append(modules, md)
		}
		md.cells = append(md.cells, base)
	}

	var wheels []wheelDef
	class, beam := classOf(f)
	w := &xmlWriter{}
	w.WriteString("\xEF\xBB\xBF")
	w.line(`<?xml version="1.0" encoding="utf-8"?>`)
	w.line(`<MA xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://schemas.malighting.de/grandma2/xml/MA http://schemas.malighting.de/grandma2/xml/2.8.123/MA.xsd" major_vers="2" minor_vers="8" stream_vers="123" xmlns="http://schemas.malighting.de/grandma2/xml/MA">`)
	w.depth++
	w.line(`<FixtureType name="%s" mode="%s">`, esc(f.Name), esc(m.Name))
	w.depth++
	w.line(`<InfoItems>`)
	w.depth++
	if strings.TrimSpace(f.Comment) != "" {
		w.line(`<Info>%s</Info>`, esc(strings.TrimSpace(f.Comment)))
	}
	w.line(`<Info type="Invisible">generator_software_name="LJ Buddy Fixture Converter"</Info>`)
	w.depth--
	w.line(`</InfoItems>`)
	short := f.ShortName
	if short == "" {
		short = f.Name
	}
	w.line(`<short_name>%s</short_name>`, esc(truncate(short, 16)))
	w.line(`<manufacturer>%s</manufacturer>`, esc(f.Manufacturer))
	w.line(`<short_manufacturer>%s</short_manufacturer>`, esc(truncate(f.Manufacturer, 8)))
	w.line(`<Modules>`)
	w.depth++
	for mi, md := range modules {
		mclass, mbeam := class, beam
		if mi > 0 {
			mclass, mbeam = "LED", "Wash"
		}
		angle := ""
		if f.BeamAngle > 0 {
			angle = fmt.Sprintf(` beam_angle="%s"`, pct(f.BeamAngle))
		}
		w.line(`<Module name="%s" class="%s" beamtype="%s"%s>`, md.name, mclass, mbeam, angle)
		w.depth++
		used := map[string]bool{}
		for _, c := range md.channels {
			if c.Attr == model.Red || c.Attr == model.Green || c.Attr == model.Blue {
				used["RGB"] = true
			}
		}
		if mi == 0 && len(md.channels) == 0 {
			w.line(`<ChannelType attribute="DIM" feature="DIMMER" preset="DIMMER" highlight_value="100">`)
			w.line(`	<ChannelFunction from="0" to="100" min_dmx_24="0" max_dmx_24="16777215" physfrom="0" physto="1" subattribute="DIM" attribute="DIM" feature="DIMMER" preset="DIMMER" />`)
			w.line(`</ChannelType>`)
		}
		for _, c := range md.channels {
			a := attrFor(c)
			if used["RGB"] {
				switch c.Attr {
				case model.Cyan:
					a.attribute = "COLORRGB12"
				case model.Magenta:
					a.attribute = "COLORRGB13"
				case model.Yellow:
					a.attribute = "COLORRGB14"
				}
			}
			if a.attribute != "DUMMY" && used[a.attribute] {
				switch second := a.attribute + "2"; {
				case (a.attribute == "DIM" || a.attribute == "SHUTTER") && !used[second]:
					a.attribute = second
				default:
					rep.Warn("MA2 no permite repetir el atributo %s en un módulo: %q queda como canal genérico.", a.attribute, c.Name)
					a = dummy
				}
			}
			used[a.attribute] = true
			writeChannel(w, c, a, md.base, &wheels)
		}
		w.depth--
		w.line(`</Module>`)
	}
	w.depth--
	w.line(`</Modules>`)
	w.line(`<Instances>`)
	w.depth++
	w.line(`<Instance module_index="0" patch="1" locked="true" />`)
	for mi, md := range modules[1:] {
		for _, base := range md.cells {
			w.line(`<Instance module_index="%d" parent_instance="0" patch="%d" locked="true" />`, mi+1, base)
		}
	}
	w.depth--
	w.line(`</Instances>`)
	if len(wheels) == 0 {
		w.line(`<Wheels />`)
	} else {
		w.line(`<Wheels>`)
		w.depth++
		for _, wd := range wheels {
			sub := wd.attr.attribute
			if strings.HasPrefix(sub, "EFFECTWHEEL") {
				sub = "EFFECTWHEELSELECT"
			}
			w.line(`<Wheel subattribute="%s" attribute="%s" feature="%s" preset="%s">`, sub, wd.attr.attribute, wd.attr.feature, wd.attr.preset)
			w.depth++
			for _, s := range wd.slots {
				if r, g, b, ok := model.ParseHex(s.Color); ok && wd.attr.preset == "COLOR" {
					w.line(`<Slot media_name="%s" r="%d" g="%d" b="%d" />`, esc(s.Name), r, g, b)
				} else {
					w.line(`<Slot media_name="%s" />`, esc(s.Name))
				}
			}
			w.depth--
			w.line(`</Wheel>`)
		}
		w.depth--
		w.line(`</Wheels>`)
	}
	w.depth--
	w.line(`</FixtureType>`)
	w.depth--
	w.line(`</MA>`)
	return []byte(w.String())
}

func truncate(s string, n int) string {
	r := []rune(s)
	if len(r) > n {
		return string(r[:n])
	}
	return s
}

func subattribute(a maAttr, r model.Range) string {
	base := a.attribute
	switch r.Kind {
	case model.RangeStrobe:
		return "STROBE"
	case model.RangeSpin:
		switch {
		case strings.HasSuffix(base, "_POS"):
			return strings.TrimSuffix(base, "_POS") + "_ROT"
		case strings.HasPrefix(base, "EFFECTINDEXROTATE"):
			return "EFFECTROTATE"
		case strings.HasPrefix(base, "COLOR") || strings.HasPrefix(base, "GOBO"):
			return base + "_SPIN"
		}
	case model.RangeSlot:
		if strings.HasPrefix(base, "EFFECTWHEEL") {
			return "EFFECTWHEELSELECT"
		}
	}
	return base
}

func writeChannel(w *xmlWriter, c model.Channel, a maAttr, base int, wheels *[]wheelDef) {
	attrs := fmt.Sprintf(`attribute="%s" feature="%s" preset="%s" coarse="%d"`, a.attribute, a.feature, a.preset, c.Offsets[0]-base+1)
	if len(c.Offsets) > 1 {
		attrs += fmt.Sprintf(` fine="%d"`, c.Offsets[1]-base+1)
	}
	if c.Default > 0 {
		def := c.Default
		if len(c.Offsets) > 1 {
			def <<= 8
			if c.Default == 128 {
				def = 32768
			}
		}
		attrs += fmt.Sprintf(` default="%d"`, def)
	}
	if c.Attr == model.Dimmer || c.Attr.IsColorMix() {
		attrs += ` highlight_value="100"`
	}
	if c.Attr.IsWheel() {
		attrs += ` snap="true"`
	}
	w.line(`<ChannelType %s>`, attrs)
	w.depth++
	inverted := (c.Attr == model.Cyan || c.Attr == model.Magenta || c.Attr == model.Yellow) && rgbN.MatchString(a.attribute) && len(a.attribute) == len("COLORRGB1")
	fn := func(name string, lo, hi int, sub string, fa maAttr, extra string) {
		from, to := percent(lo), percent(hi+1)
		pf, pt := "0", "1"
		if inverted {
			from, to = to, from
			pf, pt = "1", "0"
		}
		if name != "" {
			name = fmt.Sprintf(`name="%s" `, esc(name))
		}
		w.line(`<ChannelFunction %sfrom="%s" to="%s" min_dmx_24="%d" max_dmx_24="%d" physfrom="%s" physto="%s" subattribute="%s" attribute="%s" feature="%s" preset="%s"%s>`,
			name, from, to, lo<<16, (hi+1)<<16-1, pf, pt, sub, fa.attribute, fa.feature, fa.preset, extra)
	}
	if len(c.Ranges) == 0 {
		name := ""
		if a.attribute == "DUMMY" {
			name = c.Name
		}
		fn(name, 0, 255, a.attribute, a, "")
		w.line(`</ChannelFunction>`)
	} else {
		wheelNo := 0
		var slots []model.Range
		if c.Attr.IsWheel() && a.attribute != "DUMMY" {
			for _, r := range c.Ranges {
				if r.Kind == model.RangeSlot || r.Kind == model.RangeOpen {
					slots = append(slots, r)
				}
			}
			if len(slots) > 0 {
				*wheels = append(*wheels, wheelDef{attr: a, slots: slots})
				wheelNo = len(*wheels)
			}
		}
		next := 0
		slotIndex := 0
		for _, r := range c.Ranges {
			if r.From > next {
				fn("", next, r.From-1, "NOFEATURE", dummy, " /")
			}
			extra, set := "", ""
			if wheelNo > 0 && (r.Kind == model.RangeSlot || r.Kind == model.RangeOpen) {
				extra = fmt.Sprintf(` wheel="%d"`, wheelNo)
				set = fmt.Sprintf(` slot_index="%d" slot_from="0" slot_to="0"`, slotIndex)
				slotIndex++
			}
			fn(r.Name, r.From, r.To, subattribute(a, r), a, extra)
			w.depth++
			w.line(`<ChannelSet name="%s" from_dmx="%d" to_dmx="%d"%s />`, esc(r.Name), r.From, r.To, set)
			w.depth--
			w.line(`</ChannelFunction>`)
			next = r.To + 1
		}
		if next <= 255 {
			fn("", next, 255, "NOFEATURE", dummy, " /")
		}
	}
	w.depth--
	w.line(`</ChannelType>`)
}
