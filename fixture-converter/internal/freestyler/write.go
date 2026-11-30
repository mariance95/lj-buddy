package freestyler

import (
	"fmt"
	"path"
	"strconv"
	"strings"

	"github.com/mariance95/lj-buddy/fixture-converter/internal/model"
)

func fxtName(c model.Channel) string {
	var n string
	switch c.Attr {
	case model.Pan:
		n = "Pan"
	case model.Tilt:
		n = "Tilt"
	case model.ColorWheel:
		n = "Color" + strconv.Itoa(max(1, c.Index))
	case model.GoboWheel:
		n = "Gobo" + strconv.Itoa(max(1, c.Index))
	case model.GoboRotation:
		n = "GoboRot" + strconv.Itoa(max(1, c.Index))
	case model.PrismRotation:
		n = "PrismRot."
	case model.Dimmer:
		n = "Dimmer"
	case model.Shutter:
		n = "Shutter"
		if strings.Contains(strings.ToLower(c.Name), "strobe") {
			n = "Strobe"
		}
	case model.Red, model.Green, model.Blue, model.White, model.Amber, model.UV, model.Cyan, model.Magenta, model.Yellow:
		n = c.Attr.Label(0)
	default:
		n = c.Name
	}
	if c.Cell > 0 && !strings.Contains(n, strconv.Itoa(c.Cell)) {
		n = fmt.Sprintf("%s %d", n, c.Cell)
	}
	return n
}

func fineName(c model.Channel, byteIndex int) string {
	base := fxtName(c)
	switch {
	case (c.Attr == model.Pan || c.Attr == model.Tilt) && byteIndex == 1 && c.Cell == 0:
		return base + "16bit"
	case byteIndex == 1:
		return base + " fine"
	}
	return fmt.Sprintf("%s fine %d", base, byteIndex)
}

type macroDef struct {
	channel, value int
	image          string
}

// macrosFor turns named values of control-like channels into FreeStyler macro buttons.
func macrosFor(m model.Mode, nch int, p *pkg) []macroDef {
	var out []macroDef
	for _, c := range m.Channels {
		if c.Attr.IsWheel() || c.Coarse() < 1 || c.Coarse() > nch {
			continue
		}
		for _, r := range c.Ranges {
			structural := c.Attr == model.Shutter && (r.Kind == model.RangeOpen || r.Kind == model.RangeClosed || r.Kind == model.RangeStrobe && r.Image == "")
			if structural || r.Kind == model.RangeProportional || r.Name == "" || (r.Kind != model.RangeOther && r.Image == "") {
				continue
			}
			value := r.From
			if r.To > r.From {
				value = (r.From + r.To) / 2
			}
			img := p.add(imageName(r, "macro"), func() []byte { return goboIcon(len(out) + 7) })
			out = append(out, macroDef{c.Coarse(), value, img})
			if len(out) == 64 {
				return out
			}
		}
	}
	return out
}

type pkg struct {
	entries []Entry
	used    map[string]bool
}

func (p *pkg) add(name string, data func() []byte) string {
	key := strings.ToLower(name)
	if !p.used[key] {
		p.used[key] = true
		p.entries = append(p.entries, Entry{Name: name, Data: data()})
	}
	return name
}

func imageName(r model.Range, fallback string) string {
	if r.Image != "" && path.Ext(r.Image) != "" {
		return path.Base(strings.ReplaceAll(r.Image, `\`, "/"))
	}
	n := model.FileName(r.Name)
	if n == "fixture" {
		n = fallback
	}
	return n + ".bmp"
}

// WritePackage builds a .pff (fixture plus images) for one mode of a fixture.
func WritePackageFile(f model.Fixture, m model.Mode, title string, rep *model.Report) []byte {
	p := &pkg{used: map[string]bool{}}
	fxt := writeFXT(f, m, title, p, rep)
	entries := append([]Entry{{Name: model.FileName(title) + ".fxt", Data: fxt}}, p.entries...)
	return WritePackage(entries)
}

func writeFXT(f model.Fixture, m model.Mode, title string, p *pkg, rep *model.Report) []byte {
	nch := m.Footprint()
	if m.Cells() > 0 {
		rep.Warn("FreeStyler no maneja celdas o píxeles: los canales de cada celda quedan como una lista plana.")
	}
	names := make([]string, nch+1)
	defaults := make([]int, nch+1)
	off := make([]int, nch+1)
	for _, c := range m.Channels {
		if len(c.Offsets) > 2 {
			rep.Warn("El canal %q usa %d bits; en FreeStyler cada byte queda como un canal aparte.", c.Name, c.Bits())
		}
		for i, o := range c.Offsets {
			if o < 1 || o > nch {
				continue
			}
			if names[o] != "" {
				rep.Warn("El canal DMX %d está usado por dos funciones; se conserva la primera.", o)
				continue
			}
			if i == 0 {
				names[o] = fxtName(c)
				defaults[o] = c.Default
				if c.Attr == model.Dimmer || c.Attr == model.Shutter {
					off[o] = 0
				} else {
					off[o] = c.Default
				}
			} else {
				names[o] = fineName(c, i)
				if c.Attr == model.Pan || c.Attr == model.Tilt {
					defaults[o], off[o] = c.Default, c.Default
				}
			}
		}
	}
	for o := 1; o <= nch; o++ {
		if names[o] == "" {
			names[o] = "Not used"
		}
	}

	find := func(match func(model.Channel) bool) *model.Channel {
		var best *model.Channel
		for i := range m.Channels {
			c := &m.Channels[i]
			if match(*c) && (best == nil || c.Cell < best.Cell || (c.Cell == best.Cell && c.Coarse() < best.Coarse())) {
				best = c
			}
		}
		return best
	}
	byAttr := func(a model.Attr, index int) *model.Channel {
		return find(func(c model.Channel) bool { return c.Attr == a && (index == 0 || c.Index == index) })
	}
	ch := func(c *model.Channel) int {
		if c == nil {
			return 0
		}
		return c.Coarse()
	}
	blankIfZero := func(v int) string {
		if v == 0 {
			return ""
		}
		return strconv.Itoa(v)
	}
	padZero := func(v int) string {
		if v == 0 {
			return " 0 "
		}
		return strconv.Itoa(v)
	}

	var lines []string
	add := func(s ...string) { lines = append(lines, s...) }
	comment := strings.TrimSpace(f.Comment)
	if comment == "" {
		add(f.Manufacturer, "Comments:", `""`)
	} else {
		add(f.Manufacturer, "Comments:", `"`+strings.ReplaceAll(comment, `"`, "'")+`"`)
	}
	add(title, strconv.Itoa(nch))
	pan, tilt := byAttr(model.Pan, 0), byAttr(model.Tilt, 0)
	add(padZero(ch(pan)), padZero(ch(tilt)))
	add(p.add(model.FileName(f.Name)+".bmp", fixtureIcon))

	wheelFor := func(a model.Attr, index int) *model.Channel {
		return find(func(c model.Channel) bool { return c.Attr == a && c.Index == index && len(c.Ranges) > 0 })
	}
	wheels := []*model.Channel{wheelFor(model.GoboWheel, 1), wheelFor(model.ColorWheel, 1), wheelFor(model.GoboWheel, 2), wheelFor(model.ColorWheel, 2)}
	for i, c := range m.Channels {
		if (c.Attr == model.ColorWheel || c.Attr == model.GoboWheel) && c.Index > 2 {
			rep.Warn("FreeStyler admite hasta 2 ruedas de color y 2 de gobos: %q queda como canal sin slots.", m.Channels[i].Name)
		}
	}
	for w, c := range wheels {
		if c == nil {
			add("0")
			continue
		}
		add(strconv.Itoa(c.Coarse()), strconv.Itoa(len(c.Ranges)))
		for n, r := range c.Ranges {
			var img string
			if c.Attr == model.ColorWheel {
				hex := r.Color
				if hex == "" {
					hex = model.GuessColor(r.Name)
				}
				rr, gg, bb, ok := model.ParseHex(hex)
				if !ok {
					rr, gg, bb = 128, 128, 128
				}
				img = p.add(imageName(r, fmt.Sprintf("color %d", n+1)), func() []byte { return colorIcon(rr, gg, bb) })
			} else {
				num := n + w*20
				if r.Kind == model.RangeOpen || strings.EqualFold(r.Name, "open") {
					num = 0
				}
				img = p.add(imageName(r, fmt.Sprintf("gobo %d", n+1)), func() []byte { return goboIcon(num) })
			}
			add(strconv.Itoa(r.From), img)
		}
	}

	shutter := byAttr(model.Shutter, 0)
	open, closed := 255, 0
	var strobe *model.Range
	if shutter != nil {
		for i, r := range shutter.Ranges {
			switch r.Kind {
			case model.RangeOpen:
				open = r.From
			case model.RangeClosed:
				closed = r.From
			case model.RangeStrobe:
				if strobe == nil {
					strobe = &shutter.Ranges[i]
				}
			}
		}
		add(strconv.Itoa(shutter.Coarse()), strconv.Itoa(open), strconv.Itoa(closed))
	} else {
		add("0", "0", "0")
	}
	red := byAttr(model.Red, 0)
	if red != nil {
		green := find(func(c model.Channel) bool { return c.Attr == model.Green && c.Cell == red.Cell })
		blue := find(func(c model.Channel) bool { return c.Attr == model.Blue && c.Cell == red.Cell })
		add(" 1 ", strconv.Itoa(ch(red)), strconv.Itoa(ch(green)), strconv.Itoa(ch(blue)))
	} else {
		add(" 0 ")
	}
	add(names[1:]...)
	if strobe != nil {
		add(strconv.Itoa(shutter.Coarse()), strconv.Itoa(strobe.From), strconv.Itoa((strobe.From+strobe.To)/2), strconv.Itoa(strobe.To))
	} else {
		add("", "62", "127", "255")
	}
	add(blankIfZero(ch(byAttr(model.Dimmer, 0))))
	add("", blankIfZero(ch(byAttr(model.Focus, 0))), blankIfZero(ch(byAttr(model.Zoom, 0))), "", "",
		blankIfZero(ch(byAttr(model.GoboRotation, 1))), blankIfZero(ch(byAttr(model.GoboRotation, 2))),
		blankIfZero(ch(byAttr(model.PrismRotation, 0))))
	macros := macrosFor(m, nch, p)
	add("Macros", fmt.Sprintf(" %d ", len(macros)+2))
	for _, mc := range macros {
		for o := 1; o <= nch; o++ {
			if o == mc.channel {
				add(strconv.Itoa(mc.value))
			} else {
				add("-1 ")
			}
		}
		add(mc.image)
	}
	add("", " 0 ", "", "0", "0", "0", "0", "0", " 0 ", "", "", "", " 0 ", " 0 ", "", "", "0", "255", "", "", "", "", "")
	for o := 1; o <= nch; o++ {
		add(strconv.Itoa(defaults[o]))
	}
	add("", "")
	for o := 1; o <= nch; o++ {
		add(strconv.Itoa(off[o]))
	}
	for range macros {
		add("1", "")
	}
	for i := 0; i < 14; i++ {
		add("")
	}
	add("0", "0-0-0-0")
	for i := 0; i < 14; i++ {
		add("")
	}
	return encode(strings.Join(lines, "\r\n"))
}
