// Package model is the format-neutral fixture description every reader produces and every
// writer consumes. It is also the LJ Buddy fixture format.
package model

import (
	"fmt"
	"sort"
	"strings"
)

type Kind string

const (
	KindMovingHead Kind = "moving-head"
	KindScanner    Kind = "scanner"
	KindLED        Kind = "led"
	KindStrobe     Kind = "strobe"
	KindLaser      Kind = "laser"
	KindEffect     Kind = "effect"
	KindDimmer     Kind = "dimmer"
	KindOther      Kind = "other"
)

type Attr string

const (
	Dimmer        Attr = "dimmer"
	Shutter       Attr = "shutter"
	Pan           Attr = "pan"
	Tilt          Attr = "tilt"
	PanTiltSpeed  Attr = "pan-tilt-speed"
	Red           Attr = "red"
	Green         Attr = "green"
	Blue          Attr = "blue"
	White         Attr = "white"
	WarmWhite     Attr = "warm-white"
	CoolWhite     Attr = "cool-white"
	Amber         Attr = "amber"
	UV            Attr = "uv"
	Lime          Attr = "lime"
	Cyan          Attr = "cyan"
	Magenta       Attr = "magenta"
	Yellow        Attr = "yellow"
	CTO           Attr = "cto"
	ColorWheel    Attr = "color-wheel"
	ColorMacro    Attr = "color-macro"
	Hue           Attr = "hue"
	Saturation    Attr = "saturation"
	GoboWheel     Attr = "gobo-wheel"
	GoboRotation  Attr = "gobo-rotation"
	Prism         Attr = "prism"
	PrismRotation Attr = "prism-rotation"
	Focus         Attr = "focus"
	Zoom          Attr = "zoom"
	Iris          Attr = "iris"
	Frost         Attr = "frost"
	Effect        Attr = "effect"
	EffectSpeed   Attr = "effect-speed"
	Lamp          Attr = "lamp"
	Reset         Attr = "reset"
	Control       Attr = "control"
	Generic       Attr = "generic"
)

// Indexed reports whether the attribute is numbered (wheel 1, wheel 2...).
func (a Attr) Indexed() bool {
	switch a {
	case ColorWheel, GoboWheel, GoboRotation, Prism, PrismRotation:
		return true
	}
	return false
}

// IsWheel reports whether the channel selects slots of a physical wheel.
func (a Attr) IsWheel() bool {
	return a == ColorWheel || a == GoboWheel || a == Prism
}

func (a Attr) IsColorMix() bool {
	switch a {
	case Red, Green, Blue, White, WarmWhite, CoolWhite, Amber, UV, Lime, Cyan, Magenta, Yellow:
		return true
	}
	return false
}

var labels = map[Attr]string{
	Dimmer: "Dimmer", Shutter: "Shutter", Pan: "Pan", Tilt: "Tilt", PanTiltSpeed: "Pan/Tilt Speed",
	Red: "Red", Green: "Green", Blue: "Blue", White: "White", WarmWhite: "Warm White", CoolWhite: "Cool White",
	Amber: "Amber", UV: "UV", Lime: "Lime", Cyan: "Cyan", Magenta: "Magenta", Yellow: "Yellow", CTO: "CTO",
	ColorWheel: "Color Wheel", ColorMacro: "Color Macro", Hue: "Hue", Saturation: "Saturation",
	GoboWheel: "Gobo Wheel", GoboRotation: "Gobo Rotation", Prism: "Prism", PrismRotation: "Prism Rotation",
	Focus: "Focus", Zoom: "Zoom", Iris: "Iris", Frost: "Frost", Effect: "Effects", EffectSpeed: "Effect Speed",
	Lamp: "Lamp", Reset: "Reset", Control: "Control", Generic: "Generic",
}

func (a Attr) Label(index int) string {
	l, ok := labels[a]
	if !ok {
		l = string(a)
	}
	if a.Indexed() && index > 0 {
		return fmt.Sprintf("%s %d", l, index)
	}
	return l
}

type RangeKind string

const (
	RangeSlot         RangeKind = "slot"
	RangeSpin         RangeKind = "spin"
	RangeIndex        RangeKind = "index"
	RangeStrobe       RangeKind = "strobe"
	RangeOpen         RangeKind = "open"
	RangeClosed       RangeKind = "closed"
	RangeProportional RangeKind = "proportional"
	RangeOther        RangeKind = "other"
)

// Range is a named DMX span of a channel, in 8-bit values of its coarse byte.
type Range struct {
	From  int       `json:"from"`
	To    int       `json:"to"`
	Name  string    `json:"name"`
	Kind  RangeKind `json:"kind"`
	Color string    `json:"color,omitempty"`
	Image string    `json:"image,omitempty"`
}

type Channel struct {
	Name    string  `json:"name"`
	Attr    Attr    `json:"attribute"`
	Index   int     `json:"index,omitempty"`
	Cell    int     `json:"cell,omitempty"`
	Offsets []int   `json:"offsets"`
	Default int     `json:"default"`
	Ranges  []Range `json:"ranges,omitempty"`
}

func (c Channel) Coarse() int {
	if len(c.Offsets) == 0 {
		return 0
	}
	return c.Offsets[0]
}

func (c Channel) Bits() int { return 8 * len(c.Offsets) }

type Mode struct {
	Name     string    `json:"name"`
	Channels []Channel `json:"channels"`
}

// Footprint is the number of DMX channels the mode occupies.
func (m Mode) Footprint() int {
	n := 0
	for _, c := range m.Channels {
		for _, o := range c.Offsets {
			n = max(n, o)
		}
	}
	return n
}

func (m Mode) Cells() int {
	n := 0
	for _, c := range m.Channels {
		n = max(n, c.Cell)
	}
	return n
}

func (m *Mode) Sort() {
	sort.SliceStable(m.Channels, func(i, j int) bool { return m.Channels[i].Coarse() < m.Channels[j].Coarse() })
}

type Fixture struct {
	Manufacturer string  `json:"manufacturer"`
	Name         string  `json:"name"`
	ShortName    string  `json:"shortName,omitempty"`
	Comment      string  `json:"comment,omitempty"`
	Kind         Kind    `json:"kind"`
	BeamAngle    float64 `json:"beamAngle,omitempty"`
	WeightKg     float64 `json:"weightKg,omitempty"`
	PanDegrees   float64 `json:"panDegrees,omitempty"`
	TiltDegrees  float64 `json:"tiltDegrees,omitempty"`
	Modes        []Mode  `json:"modes"`
}

func (f Fixture) Key() string {
	return strings.ToLower(strings.TrimSpace(f.Manufacturer)) + "\x00" + strings.ToLower(strings.TrimSpace(f.Name))
}

// Clean sorts channels and ranges, clamps values and drops overlapping ranges so every
// writer can rely on tidy input.
func (f *Fixture) Clean() {
	for mi := range f.Modes {
		m := &f.Modes[mi]
		m.Sort()
		type slot struct {
			attr        Attr
			index, cell int
		}
		used := map[slot]bool{}
		for ci := range m.Channels {
			c := &m.Channels[ci]
			if c.Attr.Indexed() {
				c.Index = max(c.Index, 1)
				for used[slot{c.Attr, c.Index, c.Cell}] {
					c.Index++
				}
				used[slot{c.Attr, c.Index, c.Cell}] = true
			}
			if c.Name == "" {
				c.Name = c.Attr.Label(c.Index)
			}
			c.Default = clamp(c.Default)
			c.Ranges = tidyRanges(c.Ranges)
		}
	}
}

func tidyRanges(rs []Range) []Range {
	for i := range rs {
		rs[i].From, rs[i].To = clamp(rs[i].From), clamp(rs[i].To)
		if rs[i].From > rs[i].To {
			rs[i].From, rs[i].To = rs[i].To, rs[i].From
		}
		rs[i].Name = strings.TrimSpace(rs[i].Name)
	}
	sort.SliceStable(rs, func(i, j int) bool { return rs[i].From < rs[j].From })
	out := rs[:0]
	last := -1
	for _, r := range rs {
		if r.From <= last {
			if r.To <= last {
				continue
			}
			r.From = last + 1
		}
		out = append(out, r)
		last = r.To
	}
	if len(out) == 0 {
		return nil
	}
	return out
}

func clamp(v int) int { return min(255, max(0, v)) }

// Report collects what could not be converted exactly.
type Report struct {
	Warnings []string
}

func (r *Report) Warn(format string, args ...any) {
	if r == nil {
		return
	}
	msg := fmt.Sprintf(format, args...)
	for _, w := range r.Warnings {
		if w == msg {
			return
		}
	}
	r.Warnings = append(r.Warnings, msg)
}
