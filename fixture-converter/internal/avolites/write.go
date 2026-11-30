package avolites

import (
	"fmt"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/mariance95/lj-buddy/fixture-converter/internal/model"
)

type d4Attr struct {
	id, group string
	wheel     int
}

func d4For(c model.Channel) d4Attr {
	idx := max(1, c.Index)
	switch c.Attr {
	case model.Dimmer:
		return d4Attr{"Dimmer", "I", 1}
	case model.Shutter:
		return d4Attr{"Shutter", "I", 4}
	case model.Pan:
		return d4Attr{"Pan", "P", 2}
	case model.Tilt:
		return d4Attr{"Tilt", "P", 3}
	case model.PanTiltSpeed:
		return d4Attr{"P/T_Speed", "S", 25}
	case model.Red:
		return d4Attr{"Red", "C", 10}
	case model.Green:
		return d4Attr{"Green", "C", 11}
	case model.Blue:
		return d4Attr{"Blue", "C", 12}
	case model.Cyan:
		return d4Attr{"Cyan", "C", 10}
	case model.Magenta:
		return d4Attr{"Magenta", "C", 11}
	case model.Yellow:
		return d4Attr{"Yellow", "C", 12}
	case model.White:
		return d4Attr{"White", "C", 40}
	case model.WarmWhite:
		return d4Attr{"Warm_White", "C", 43}
	case model.CoolWhite:
		return d4Attr{"Cool_White", "C", 44}
	case model.Amber:
		return d4Attr{"Amber", "C", 41}
	case model.UV:
		return d4Attr{"UV", "C", 42}
	case model.Lime:
		return d4Attr{"Lime", "C", 45}
	case model.CTO:
		return d4Attr{"CTO", "C", 9}
	case model.ColorWheel:
		return d4Attr{fmt.Sprintf("Colour%d", idx), "C", []int{8, 38, 68}[min(idx, 3)-1]}
	case model.ColorMacro:
		return d4Attr{"LED_Col_Macro", "C", 7}
	case model.Hue:
		return d4Attr{"Hue", "C", 46}
	case model.Saturation:
		return d4Attr{"Saturation", "C", 47}
	case model.GoboWheel:
		return d4Attr{fmt.Sprintf("Gobo%d", idx), "G", []int{14, 17, 47}[min(idx, 3)-1]}
	case model.GoboRotation:
		return d4Attr{fmt.Sprintf("Gobo%dRot", idx), "G", []int{15, 18, 48}[min(idx, 3)-1]}
	case model.Prism:
		return d4Attr{fmt.Sprintf("Prism_%d", idx), "B", []int{22, 52, 82}[min(idx, 3)-1]}
	case model.PrismRotation:
		return d4Attr{fmt.Sprintf("Prism_%d_Rot", idx), "B", []int{23, 53, 83}[min(idx, 3)-1]}
	case model.Focus:
		return d4Attr{"Focus", "B", 20}
	case model.Zoom:
		return d4Attr{"Zoom", "B", 51}
	case model.Iris:
		return d4Attr{"Iris", "B", 21}
	case model.Frost:
		return d4Attr{"Frost", "B", 19}
	case model.Effect:
		return d4Attr{"Effects", "E", 24}
	case model.EffectSpeed:
		return d4Attr{"Effect_Speed", "E", 26}
	case model.Lamp:
		return d4Attr{"Lamp", "S", 30}
	case model.Reset:
		return d4Attr{"Reset", "S", 29}
	case model.Control:
		return d4Attr{"Control", "S", 28}
	}
	return d4Attr{"", "S", 0}
}

var escaper = strings.NewReplacer("&", "&amp;", "<", "&lt;", ">", "&gt;", `"`, "&quot;", "\r", " ", "\n", " ", "\t", " ")

func esc(s string) string { return escaper.Replace(s) }

func idFromName(name string) string {
	var b strings.Builder
	for _, r := range name {
		switch {
		case r >= 'a' && r <= 'z', r >= 'A' && r <= 'Z', r >= '0' && r <= '9':
			b.WriteRune(r)
		case r == ' ' || r == '_' || r == '-' || r == '/':
			b.WriteRune('_')
		}
	}
	s := strings.Trim(b.String(), "_")
	if s == "" {
		return "Channel"
	}
	return s
}

// baseName strips the " N" cell suffix the readers add, so cells share one attribute.
func baseName(c model.Channel) string {
	if c.Cell > 0 {
		return strings.TrimSuffix(c.Name, " "+strconv.Itoa(c.Cell))
	}
	return c.Name
}

type attrDef struct {
	id, name, group string
	channel         model.Channel
	signature       string
}

func signature(c model.Channel) string {
	var b strings.Builder
	fmt.Fprintf(&b, "%d|%s|", len(c.Offsets), c.Attr)
	for _, r := range c.Ranges {
		fmt.Fprintf(&b, "%d-%d-%s-%s;", r.From, r.To, r.Name, r.Kind)
	}
	return b.String()
}

type registry struct {
	defs  []*attrDef
	bySig map[string]*attrDef
	ids   map[string]bool
}

func (r *registry) get(c model.Channel) *attrDef {
	base := d4For(c)
	id := base.id
	if id == "" {
		id = idFromName(baseName(c))
	}
	sig := id + "|" + signature(c)
	if d, ok := r.bySig[sig]; ok {
		return d
	}
	unique := id
	for n := 2; r.ids[unique]; n++ {
		unique = fmt.Sprintf("%s_%d", id, n)
	}
	r.ids[unique] = true
	name := baseName(c)
	if base.id != "" && c.Attr != model.Generic {
		name = c.Attr.Label(c.Index)
		if c.Attr == model.Shutter && strings.Contains(strings.ToLower(c.Name), "strobe") {
			name = "Strobe"
		}
	}
	d := &attrDef{id: unique, name: name, group: base.group, channel: c, signature: sig}
	r.defs = append(r.defs, d)
	r.bySig[sig] = d
	return d
}

func display(name string, proportional bool, bits int) string {
	n := strings.ReplaceAll(name, "'", "")
	if !proportional {
		return "'" + n + "'"
	}
	if bits > 8 {
		return "'%.2f%%',0.00~100.00"
	}
	if n == "" {
		return "'%.1f%%',0.0~100.0"
	}
	return "'" + n + " %.1f%%',0.0~100.0"
}

func scale(v, bits int, high bool) int {
	if bits <= 8 {
		return v
	}
	shift := bits - 8
	if high {
		return v<<shift | (1<<shift - 1)
	}
	return v << shift
}

func writeAttribute(b *strings.Builder, d *attrDef) {
	c := d.channel
	bits := c.Bits()
	size := ""
	if len(c.Offsets) > 1 {
		size = fmt.Sprintf(` Size="%d"`, len(c.Offsets))
	}
	fmt.Fprintf(b, "    <Attribute ID=\"%s\" Name=\"%s\" Description=\"\" Group=\"%s\"%s>\r\n", esc(d.id), esc(d.name), d.group, size)
	type fn struct {
		name, disp string
		lo, hi     int
		wheelPos   int
		colour     string
		prop       bool
	}
	var fns []fn
	if len(c.Ranges) == 0 {
		fns = append(fns, fn{name: d.name, disp: display("", true, bits), lo: 0, hi: scale(255, bits, true), prop: true})
	} else {
		slot := 0
		for _, r := range c.Ranges {
			prop := r.To > r.From && (r.Kind == model.RangeProportional || r.Kind == model.RangeSpin || r.Kind == model.RangeStrobe || r.Kind == model.RangeIndex)
			f := fn{name: r.Name, disp: display(r.Name, prop, 8), lo: scale(r.From, bits, false), hi: scale(r.To, bits, true), prop: prop}
			if c.Attr.IsWheel() && (r.Kind == model.RangeSlot || r.Kind == model.RangeOpen) {
				slot++
				f.wheelPos = slot
			}
			if hex := r.Color; hex != "" {
				if rr, gg, bb, ok := model.ParseHex(hex); ok {
					f.colour = fmt.Sprintf("%d,%d,%d", rr, gg, bb)
				}
			}
			fns = append(fns, f)
		}
	}
	locate := "1"
	for i, f := range fns {
		lo, hi := scale(c.Default, bits, false), scale(c.Default, bits, true)
		if lo >= f.lo && lo <= f.hi || hi >= f.lo && hi <= f.hi {
			locate = strconv.Itoa(i + 1)
			if f.prop && f.hi > f.lo {
				locate += ":" + strconv.FormatFloat(float64(lo-f.lo)*100/float64(f.hi-f.lo), 'f', 0, 64)
			}
			break
		}
	}
	fmt.Fprintf(b, "      <Locate Locate=\"%s\" PowerOn=\"%s\" />\r\n", locate, locate)
	for i, f := range fns {
		extra := ""
		if f.wheelPos > 0 {
			extra += fmt.Sprintf(` WheelPosition="%d"`, f.wheelPos-1)
		}
		if f.colour != "" {
			extra += fmt.Sprintf(` Colour="%s"`, f.colour)
		}
		fmt.Fprintf(b, "      <Function ID=\"%d\" Name=\"%s\" Display=\"%s\" Dmx=\"%d~%d\"%s />\r\n", i+1, esc(f.name), esc(f.disp), f.lo, f.hi, extra)
	}
	b.WriteString("    </Attribute>\r\n")
}

func offsetsString(offs []int, base int) string {
	parts := make([]string, len(offs))
	for i, o := range offs {
		parts[i] = strconv.Itoa(o - base + 1)
	}
	return strings.Join(parts, ",")
}

type wheelAlloc map[int]bool

func (w wheelAlloc) take(preferred int) int {
	if preferred > 0 && !w[preferred] {
		w[preferred] = true
		return preferred
	}
	for n := 60; ; n++ {
		if !w[n] {
			w[n] = true
			return n
		}
	}
}

func focusType(f model.Fixture) string {
	switch f.Kind {
	case model.KindMovingHead:
		return "Head"
	case model.KindScanner:
		return "Mirror"
	}
	return "Fixed"
}

func cellTemplate(chs []model.Channel) (string, int) {
	base := 1 << 30
	for _, c := range chs {
		base = min(base, c.Coarse())
	}
	var parts []string
	for _, c := range chs {
		parts = append(parts, fmt.Sprintf("%s/%d/%s/%s", c.Attr, c.Index, offsetsString(c.Offsets, base), signature(c)))
	}
	return strings.Join(parts, ";"), base
}

// Write produces a personality with every mode of the fixture.
func Write(f model.Fixture, source string, rep *model.Report) []byte {
	reg := &registry{bySig: map[string]*attrDef{}, ids: map[string]bool{}}
	type cellRef struct {
		name, link string
		base       int
		defs       []*attrDef
	}
	type hiddenMode struct {
		name     string
		channels int
		includes []string
	}
	var modesXML []string
	var hidden []hiddenMode
	templates := map[string]string{}
	for _, m := range f.Modes {
		m.Sort()
		physical := fmt.Sprintf("    <Physical>\r\n      <Bulb Type=\"\" Lumens=\"\" ColourTemp=\"\" />\r\n      <Lens Name=\"\" Degrees=\"%s\" />\r\n      <Weight Kg=\"%s\" />\r\n      <Size Height=\"\" Width=\"\" Depth=\"\" />\r\n      <Focus Type=\"%s\" PanMax=\"%s\" TiltMax=\"%s\" PanMaxSpeed=\"0\" TiltMaxSpeed=\"0\" />\r\n    </Physical>\r\n",
			num(f.BeamAngle), num(f.WeightKg), focusType(f), numOr(f.PanDegrees, f.Kind == model.KindMovingHead, 540), numOr(f.TiltDegrees, f.Kind == model.KindMovingHead, 270))
		var b strings.Builder
		fmt.Fprintf(&b, "  <Mode Name=\"%s\" Channels=\"%d\">\r\n", esc(m.Name), m.Footprint())
		b.WriteString("    <Import PearlRef=\"\" DiamondRef=\"\" WysiwygRef=\"\" />\r\n")
		b.WriteString(physical)
		wheels := wheelAlloc{}
		var main []string
		cells := map[int][]model.Channel{}
		for _, c := range m.Channels {
			if c.Cell > 0 {
				cells[c.Cell] = append(cells[c.Cell], c)
				continue
			}
			d := reg.get(c)
			main = append(main, fmt.Sprintf(`<Attribute ID="%s" ChannelOffset="%s" Wheel="%d" />`, esc(d.id), offsetsString(c.Offsets, 1), wheels.take(d4For(c).wheel)))
		}
		if len(cells) == 0 {
			if len(main) == 0 {
				b.WriteString("    <Include />\r\n")
			} else {
				b.WriteString("    <Include>\r\n")
				for _, l := range main {
					b.WriteString("      " + l + "\r\n")
				}
				b.WriteString("    </Include>\r\n")
			}
		} else {
			b.WriteString("    <Include />\r\n    <Cells>\r\n      <Master>\r\n")
			for _, l := range main {
				b.WriteString("        " + l + "\r\n")
			}
			var keys []int
			for k := range cells {
				keys = append(keys, k)
			}
			sort.Ints(keys)
			var refs []cellRef
			masterIDs := map[string]bool{}
			for _, k := range keys {
				sig, base := cellTemplate(cells[k])
				link, ok := templates[sig]
				var defs []*attrDef
				if !ok {
					link = fmt.Sprintf("Cell %d", len(templates)+1)
					templates[sig] = link
					hm := hiddenMode{name: link}
					for _, c := range cells[k] {
						d := reg.get(c)
						hm.includes = append(hm.includes, fmt.Sprintf(`<Attribute ID="%s" ChannelOffset="%s" Wheel="%d" />`, esc(d.id), offsetsString(c.Offsets, base), d4For(c).wheel))
						for _, o := range c.Offsets {
							hm.channels = max(hm.channels, o-base+1)
						}
					}
					hidden = append(hidden, hm)
				}
				for _, c := range cells[k] {
					d := reg.get(c)
					defs = append(defs, d)
					if !masterIDs[d.id] {
						masterIDs[d.id] = true
						fmt.Fprintf(&b, "        <Attribute ID=\"%s\" Wheel=\"%d\" />\r\n", esc(d.id), wheels.take(d4For(c).wheel))
					}
				}
				refs = append(refs, cellRef{name: fmt.Sprintf("Cell %d", k), link: link, base: base, defs: defs})
			}
			b.WriteString("      </Master>\r\n")
			for i, r := range refs {
				fmt.Fprintf(&b, "      <Cell ID=\"Cell%d\" Name=\"%s\" ChannelOffset=\"%d\" ModeLink=\"%s\" X=\"%d\" Y=\"0\">\r\n", i+1, esc(r.name), r.base, esc(r.link), i)
				for _, d := range r.defs {
					fmt.Fprintf(&b, "        <AttributeLink SourceId=\"%s\" TargetId=\"%s\" />\r\n", esc(d.id), esc(d.id))
				}
				b.WriteString("      </Cell>\r\n")
			}
			b.WriteString("    </Cells>\r\n")
		}
		b.WriteString("  </Mode>\r\n")
		modesXML = append(modesXML, b.String())
	}

	var b strings.Builder
	b.WriteString("\xEF\xBB\xBF<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n")
	short := f.ShortName
	if short == "" {
		short = f.Name
	}
	fmt.Fprintf(&b, "<Fixture Name=\"%s\" ShortName=\"%s\" Company=\"%s\">\r\n", esc(f.Name), esc(truncate(short, 16)), esc(f.Manufacturer))
	comment := "Converted with LJ Buddy Fixture Converter"
	if source != "" {
		comment += " from " + source
	}
	fmt.Fprintf(&b, "  <History Date=\"%s\" Author=\"LJ Buddy Fixture Converter\" Comment=\"%s\" />\r\n", time.Now().Format("02-01-06"), esc(comment))
	if strings.TrimSpace(f.Comment) != "" {
		fmt.Fprintf(&b, "  <History Date=\"%s\" Author=\"Notes\" Comment=\"%s\" />\r\n", time.Now().Format("02-01-06"), esc(strings.ReplaceAll(strings.TrimSpace(f.Comment), "\n", " / ")))
	}
	b.WriteString("  <Control>\r\n")
	for _, d := range reg.defs {
		writeAttribute(&b, d)
	}
	b.WriteString("  </Control>\r\n")
	for _, m := range modesXML {
		b.WriteString(m)
	}
	for _, h := range hidden {
		fmt.Fprintf(&b, "  <Mode Name=\"%s\" Channels=\"%d\" Hidden=\"True\">\r\n    <Include>\r\n", esc(h.name), h.channels)
		for _, l := range h.includes {
			b.WriteString("      " + l + "\r\n")
		}
		b.WriteString("    </Include>\r\n  </Mode>\r\n")
	}
	b.WriteString("</Fixture>\r\n")
	return []byte(b.String())
}

func num(v float64) string {
	if v == 0 {
		return ""
	}
	return strconv.FormatFloat(v, 'f', -1, 64)
}

func numOr(v float64, use bool, fallback float64) string {
	if v > 0 {
		return num(v)
	}
	if use {
		return num(fallback)
	}
	return "0"
}

func truncate(s string, n int) string {
	r := []rune(s)
	if len(r) > n {
		return string(r[:n])
	}
	return s
}
