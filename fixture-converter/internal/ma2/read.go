// Package ma2 reads and writes grandMA2 / dot2 fixture types (.xml, and the gzipped .xmlp
// files of the built-in libraries). Both consoles share the format.
package ma2

import (
	"bytes"
	"compress/gzip"
	"encoding/xml"
	"errors"
	"fmt"
	"io"
	"regexp"
	"sort"
	"strconv"
	"strings"

	"github.com/mariance95/lj-buddy/fixture-converter/internal/model"
)

type doc struct {
	FixtureType fixtureType `xml:"FixtureType"`
}

type fixtureType struct {
	Name              string     `xml:"name,attr"`
	Mode              string     `xml:"mode,attr"`
	Infos             []info     `xml:"InfoItems>Info"`
	ShortName         string     `xml:"short_name"`
	Manufacturer      string     `xml:"manufacturer"`
	ShortManufacturer string     `xml:"short_manufacturer"`
	Modules           []module   `xml:"Modules>Module"`
	Instances         []instance `xml:"Instances>Instance"`
	Wheels            []wheel    `xml:"Wheels>Wheel"`
}

type info struct {
	Type string `xml:"type,attr"`
	Text string `xml:",chardata"`
}

type module struct {
	Name      string        `xml:"name,attr"`
	Class     string        `xml:"class,attr"`
	BeamType  string        `xml:"beamtype,attr"`
	BeamAngle string        `xml:"beam_angle,attr"`
	Channels  []channelType `xml:"ChannelType"`
}

type channelType struct {
	Attribute string     `xml:"attribute,attr"`
	Coarse    string     `xml:"coarse,attr"`
	Fine      string     `xml:"fine,attr"`
	Default   string     `xml:"default,attr"`
	Functions []function `xml:"ChannelFunction"`
}

type function struct {
	Name         string       `xml:"name,attr"`
	From         string       `xml:"from,attr"`
	To           string       `xml:"to,attr"`
	MinDMX       string       `xml:"min_dmx_24,attr"`
	MaxDMX       string       `xml:"max_dmx_24,attr"`
	PhysFrom     string       `xml:"physfrom,attr"`
	PhysTo       string       `xml:"physto,attr"`
	Subattribute string       `xml:"subattribute,attr"`
	Attribute    string       `xml:"attribute,attr"`
	Wheel        string       `xml:"wheel,attr"`
	Sets         []channelSet `xml:"ChannelSet"`
}

type channelSet struct {
	Name       string `xml:"name,attr"`
	FromDMX    string `xml:"from_dmx,attr"`
	ToDMX      string `xml:"to_dmx,attr"`
	SlotIndex  string `xml:"slot_index,attr"`
	AutoCreate string `xml:"auto_create,attr"`
}

type instance struct {
	ModuleIndex int    `xml:"module_index,attr"`
	Patch       string `xml:"patch,attr"`
}

type wheel struct {
	Attribute string `xml:"attribute,attr"`
	Slots     []slot `xml:"Slot"`
}

type slot struct {
	MediaName string `xml:"media_name,attr"`
	MediaFile string `xml:"media_filename,attr"`
	R         string `xml:"r,attr"`
	G         string `xml:"g,attr"`
	B         string `xml:"b,attr"`
}

// Unpack returns the plain XML of a .xml or .xmlp file.
func Unpack(data []byte) ([]byte, error) {
	if len(data) > 2 && data[0] == 0x1f && data[1] == 0x8b {
		z, err := gzip.NewReader(bytes.NewReader(data))
		if err != nil {
			return nil, err
		}
		if data, err = io.ReadAll(z); err != nil {
			return nil, err
		}
	}
	if bytes.HasPrefix(data, []byte("MA DATA")) && len(data) > 16 {
		data = data[16:]
	}
	return bytes.TrimPrefix(data, []byte("\xEF\xBB\xBF")), nil
}

func num(s string) int {
	f, _ := strconv.ParseFloat(strings.TrimSpace(s), 64)
	return int(f)
}

func flt(s string) float64 {
	f, _ := strconv.ParseFloat(strings.TrimSpace(s), 64)
	return f
}

var rgbN = regexp.MustCompile(`^COLORRGB(\d+)$`)

// attrOf maps an MA attribute name to the neutral model.
func attrOf(ct channelType) (model.Attr, int) {
	a := strings.ToUpper(ct.Attribute)
	inverted := len(ct.Functions) > 0 && flt(ct.Functions[0].From) > flt(ct.Functions[0].To) && flt(ct.Functions[0].From) == 100
	if m := rgbN.FindStringSubmatch(a); m != nil {
		switch m[1] {
		case "1":
			if inverted {
				return model.Cyan, 0
			}
			return model.Red, 0
		case "2":
			if inverted {
				return model.Magenta, 0
			}
			return model.Green, 0
		case "3":
			if inverted {
				return model.Yellow, 0
			}
			return model.Blue, 0
		case "4":
			return model.Amber, 0
		case "5":
			return model.White, 0
		case "6":
			return model.WarmWhite, 0
		case "7":
			return model.CoolWhite, 0
		case "12":
			return model.Cyan, 0
		case "13":
			return model.Magenta, 0
		case "14":
			return model.Yellow, 0
		case "15":
			return model.UV, 0
		case "19":
			return model.Lime, 0
		}
		return model.Generic, 0
	}
	switch a {
	case "DIM", "DIM2":
		return model.Dimmer, 0
	case "SHUTTER", "SHUTTER2":
		return model.Shutter, 0
	case "PAN":
		return model.Pan, 0
	case "TILT":
		return model.Tilt, 0
	case "POSITIONMSPEED":
		return model.PanTiltSpeed, 0
	case "CTO", "CTC", "CTB", "COLORTEMPERATURE":
		return model.CTO, 0
	case "COLOR1":
		return model.ColorWheel, 1
	case "COLOR2":
		return model.ColorWheel, 2
	case "COLOR3":
		return model.ColorWheel, 3
	case "COLORMIXER", "COLORMIXER2", "COLORMIXER3", "COLORMACROS", "COLOURPRESET":
		return model.ColorMacro, 0
	case "HUE":
		return model.Hue, 0
	case "SATURATION":
		return model.Saturation, 0
	case "GOBO1":
		return model.GoboWheel, 1
	case "GOBO2":
		return model.GoboWheel, 2
	case "GOBO3":
		return model.GoboWheel, 3
	case "GOBO1_POS":
		return model.GoboRotation, 1
	case "GOBO2_POS":
		return model.GoboRotation, 2
	case "GOBO3_POS":
		return model.GoboRotation, 3
	case "EFFECTWHEEL":
		return model.Prism, 1
	case "EFFECTWHEEL2":
		return model.Prism, 2
	case "EFFECTINDEXROTATE":
		return model.PrismRotation, 1
	case "EFFECTINDEXROTATE2":
		return model.PrismRotation, 2
	case "ZOOM":
		return model.Zoom, 0
	case "FOCUS":
		return model.Focus, 0
	case "IRIS":
		return model.Iris, 0
	case "FROST", "HEAVYFROST", "LIGHTFROST", "FROST2":
		return model.Frost, 0
	case "EFFECTMACROS", "MACROS", "CHASE", "POSITIONMACROS":
		return model.Effect, 0
	case "EFFECTMACRORATE", "MACRORATE", "CHASERATE", "POSITIONMACRORATE", "COLORMIXMACRORATE":
		return model.EffectSpeed, 0
	case "LAMPCONTROL":
		return model.Lamp, 0
	case "FIXTUREGLOBALRESET":
		return model.Reset, 0
	}
	return model.Generic, 0
}

func prettify(attr string) string {
	s := strings.ReplaceAll(strings.ToLower(attr), "_", " ")
	if s == "" {
		return "Generic"
	}
	return strings.ToUpper(s[:1]) + s[1:]
}

func rangeKind(sub string, wheelFn bool) model.RangeKind {
	s := strings.ToUpper(sub)
	switch {
	case strings.Contains(s, "STROBE"):
		return model.RangeStrobe
	case strings.Contains(s, "SPIN") || strings.HasSuffix(s, "_ROT") || strings.Contains(s, "ROTATE") || strings.Contains(s, "RANDOM"):
		return model.RangeSpin
	case strings.HasSuffix(s, "_POS") || strings.Contains(s, "INDEX"):
		return model.RangeIndex
	case wheelFn:
		return model.RangeSlot
	}
	return model.RangeOther
}

func colorOf(s slot) string {
	if s.R == "" && s.G == "" && s.B == "" {
		return model.GuessColor(s.MediaName)
	}
	v := func(s string) int {
		if s == "" {
			return 255
		}
		return num(s)
	}
	return model.Hex(v(s.R), v(s.G), v(s.B))
}

func ranges(ct channelType, wheels []wheel, bits int) []model.Range {
	var out []model.Range
	toByte := func(v24 string) int { return num(v24) >> 16 }
	setByte := func(v string) int {
		n := num(v)
		if n > 255 && bits > 8 {
			n >>= bits - 8
		}
		return n
	}
	for _, fn := range ct.Functions {
		if strings.EqualFold(fn.Attribute, "DUMMY") || strings.EqualFold(fn.Subattribute, "NOFEATURE") {
			continue
		}
		lo, hi := toByte(fn.MinDMX), toByte(fn.MaxDMX)
		w := num(fn.Wheel)
		if w > 0 && w <= len(wheels) && len(fn.Sets) > 0 {
			slots := wheels[w-1].Slots
			for _, s := range fn.Sets {
				r := model.Range{From: setByte(s.FromDMX), To: setByte(s.ToDMX), Name: s.Name, Kind: model.RangeSlot}
				i := num(s.SlotIndex)
				if s.SlotIndex == "" {
					i = -1
					for n, sl := range slots {
						if strings.EqualFold(sl.MediaName, s.Name) {
							i = n
							break
						}
					}
					r.Kind = rangeKind(fn.Subattribute, i >= 0)
				}
				if i >= 0 && i < len(slots) {
					if r.Name == "" || s.AutoCreate == "false" {
						r.Name = slots[i].MediaName
					}
					r.Color = colorOf(slots[i])
					if slots[i].MediaFile != "" {
						r.Image = slots[i].MediaFile
					}
				}
				if n := len(out); n > 0 && s.AutoCreate == "false" && out[n-1].Name == r.Name && out[n-1].To+1 >= r.From {
					out[n-1].To = max(out[n-1].To, r.To)
					continue
				}
				out = append(out, r)
			}
			if n := len(out); n > 0 {
				out[n-1].To = max(out[n-1].To, hi)
			}
			continue
		}
		name := fn.Name
		if name == "" && len(fn.Sets) == 1 {
			name = fn.Sets[0].Name
		}
		kind := rangeKind(fn.Subattribute, false)
		if name == "" {
			if len(fn.Sets) > 0 && strings.EqualFold(fn.Sets[0].Name, "open") {
				kind = model.RangeOpen
			}
			name = prettify(fn.Subattribute)
		}
		lname := strings.ToLower(name)
		switch {
		case strings.HasPrefix(lname, "closed"):
			kind = model.RangeClosed
		case strings.HasPrefix(lname, "open") && kind == model.RangeOther:
			kind = model.RangeOpen
		}
		if kind == model.RangeOther && fn.PhysFrom != fn.PhysTo && hi > lo {
			kind = model.RangeProportional
		}
		out = append(out, model.Range{From: lo, To: hi, Name: name, Kind: kind})
	}
	if len(out) == 1 && out[0].From == 0 && out[0].To == 255 && (out[0].Kind == model.RangeProportional || out[0].Kind == model.RangeOther) {
		return nil
	}
	return out
}

// Read converts one MA fixture type (one mode) into the neutral model.
func Read(data []byte, rep *model.Report) (model.Fixture, error) {
	plain, err := Unpack(data)
	if err != nil {
		return model.Fixture{}, fmt.Errorf("no se pudo descomprimir: %w", err)
	}
	var d doc
	dec := xml.NewDecoder(bytes.NewReader(plain))
	dec.Strict = false
	dec.AutoClose = []string{"Slot", "ChannelSet", "Instance", "Size"}
	if err := dec.Decode(&d); err != nil {
		return model.Fixture{}, fmt.Errorf("XML de MA inválido: %w", err)
	}
	ft := d.FixtureType
	if ft.Name == "" && len(ft.Modules) == 0 {
		return model.Fixture{}, errors.New("el archivo no contiene un FixtureType de MA")
	}
	f := model.Fixture{Manufacturer: ft.Manufacturer, Name: ft.Name, ShortName: ft.ShortName, Kind: model.KindOther}
	var notes []string
	for _, i := range ft.Infos {
		if i.Type == "" && strings.TrimSpace(i.Text) != "" {
			notes = append(notes, strings.TrimSpace(i.Text))
		}
	}
	f.Comment = strings.Join(notes, "\n")
	if len(ft.Modules) > 0 {
		m := ft.Modules[0]
		f.BeamAngle = flt(m.BeamAngle)
		switch {
		case m.Class == "Headmover":
			f.Kind = model.KindMovingHead
		case m.Class == "Mirror":
			f.Kind = model.KindScanner
		case m.BeamType == "Effect":
			f.Kind = model.KindEffect
		case m.Class == "LED":
			f.Kind = model.KindLED
		case m.Class == "Conventional":
			f.Kind = model.KindDimmer
		}
	}
	instances := ft.Instances
	if len(instances) == 0 {
		instances = []instance{{ModuleIndex: 0, Patch: "1"}}
	}
	mode := model.Mode{Name: ft.Mode}
	if mode.Name == "" {
		mode.Name = "Default"
	}
	cell := 0
	for n, inst := range instances {
		if inst.ModuleIndex < 0 || inst.ModuleIndex >= len(ft.Modules) {
			continue
		}
		patch := num(inst.Patch)
		if patch == 0 {
			patch = 1
		}
		if n > 0 {
			cell++
		}
		for _, ct := range ft.Modules[inst.ModuleIndex].Channels {
			coarse := num(ct.Coarse)
			if coarse == 0 {
				continue
			}
			offs := []int{patch + coarse - 1}
			if fine := num(ct.Fine); fine > 0 {
				offs = append(offs, patch+fine-1)
			}
			attr, index := attrOf(ct)
			c := model.Channel{Attr: attr, Index: index, Cell: cell, Offsets: offs}
			if attr == model.Generic {
				c.Name = prettify(ct.Attribute)
				if len(ct.Functions) == 1 && ct.Functions[0].Name != "" {
					c.Name = ct.Functions[0].Name
				}
			} else {
				c.Name = attr.Label(index)
			}
			if cell > 0 {
				c.Name = fmt.Sprintf("%s %d", c.Name, cell)
			}
			if ct.Default != "" {
				c.Default = num(ct.Default) >> (8 * (len(offs) - 1))
			}
			c.Ranges = ranges(ct, ft.Wheels, 8*len(offs))
			mode.Channels = append(mode.Channels, c)
		}
	}
	if len(mode.Channels) == 0 {
		return model.Fixture{}, errors.New("el FixtureType no tiene canales DMX")
	}
	sort.SliceStable(mode.Channels, func(i, j int) bool { return mode.Channels[i].Coarse() < mode.Channels[j].Coarse() })
	f.Modes = []model.Mode{mode}
	f.Clean()
	return f, nil
}
