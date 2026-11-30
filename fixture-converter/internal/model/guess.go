package model

import (
	"fmt"
	"regexp"
	"strconv"
	"strings"
)

var trailingNumber = regexp.MustCompile(`(\d+)\s*$`)

func indexIn(name string) int {
	if m := trailingNumber.FindStringSubmatch(name); m != nil {
		if n, err := strconv.Atoi(m[1]); err == nil && n > 0 && n < 10 {
			return n
		}
	}
	return 1
}

// IsFineName reports whether a channel name describes the low byte of another channel.
func IsFineName(name string) bool {
	n := strings.ToLower(name)
	return strings.Contains(n, "16bit") || strings.Contains(n, "16 bit") || strings.Contains(n, "fine") ||
		strings.HasSuffix(n, " lsb") || strings.HasSuffix(n, " f")
}

// GuessAttr maps a free-text channel name to an attribute.
func GuessAttr(name string) (Attr, int) {
	n := strings.ToLower(strings.TrimSpace(name))
	n = strings.NewReplacer("_", " ", "-", " ", ".", " ").Replace(n)
	has := func(words ...string) bool {
		for _, w := range words {
			if strings.Contains(n, w) {
				return true
			}
		}
		return false
	}
	switch {
	case n == "":
		return Generic, 0
	case has("pan") && has("tilt") || has("p/t", "pt speed", "speed p", "speed x y", "movement speed", "move speed"):
		return PanTiltSpeed, 0
	case has("speed", "rate", "time") && has("eff", "fx", "auto", "program", "macro", "chase", "sound"):
		return EffectSpeed, 0
	case has("speed", " time"):
		return Generic, 0
	case has("mode") && !has("model"), has("offset", "shake", "scan", "random") && has("gobo", "color", "colour"):
		return Control, 0
	case has("pan") && !has("panel"):
		return Pan, 0
	case has("tilt"):
		return Tilt, 0
	case has("prism") && has("rot"):
		return PrismRotation, indexIn(n)
	case has("prism"):
		return Prism, indexIn(n)
	case has("gobo") && has("rot", "index", "spin"):
		return GoboRotation, indexIn(n)
	case has("gobo"):
		return GoboWheel, indexIn(n)
	case has("color", "colour") && has("macro", "preset", "program", "auto", "jump", "fade"):
		return ColorMacro, 0
	case has("color temp", "colour temp", "cto", "ctc", "cct"):
		return CTO, 0
	case has("color", "colour", "col wheel"):
		return ColorWheel, indexIn(n)
	case has("warm white", "warmwhite", "ww"):
		return WarmWhite, 0
	case has("cool white", "cold white", "coolwhite", "cw") && !has("ccw"):
		return CoolWhite, 0
	case has("white"):
		return White, 0
	case has("amber"):
		return Amber, 0
	case has("uv", "ultra violet", "ultraviolet"):
		return UV, 0
	case has("lime"):
		return Lime, 0
	case has("cyan"):
		return Cyan, 0
	case has("magenta"):
		return Magenta, 0
	case has("yellow"):
		return Yellow, 0
	case has("red") && !has("reduc"):
		return Red, 0
	case has("green"):
		return Green, 0
	case has("blue"):
		return Blue, 0
	case has("hue"):
		return Hue, 0
	case has("saturation", "sat"):
		return Saturation, 0
	case has("strobe", "shutter", "flash"):
		return Shutter, 0
	case has("dimmer", "intensity", "master", "dim") && !has("dimmer curve", "dimmer mode", "dim curve"):
		return Dimmer, 0
	case has("zoom"):
		return Zoom, 0
	case has("focus"):
		return Focus, 0
	case has("iris"):
		return Iris, 0
	case has("frost", "diffus"):
		return Frost, 0
	case has("lamp"):
		return Lamp, 0
	case has("reset"):
		return Reset, 0
	case has("effect", "fx", "auto", "program", "macro", "chase", "show", "sound", "music"):
		return Effect, 0
	case has("control", "function", "mode", "special", "fan"):
		return Control, 0
	}
	return Generic, 0
}

var namedColors = []struct {
	words []string
	hex   string
}{
	{[]string{"ultra violet", "ultraviolet", "uv", "black light", "blacklight"}, "#5a00ff"},
	{[]string{"rainbow", "split", "/", "multi"}, ""},
	{[]string{"open", "white", "no color", "nocolor"}, "#ffffff"},
	{[]string{"cto", "3200", "2700", "2500", "warm", "tungsten"}, "#ffc27a"},
	{[]string{"ctb", "5600", "6000", "7000", "8000", "daylight"}, "#d4e4ff"},
	{[]string{"light blue", "lightblue", "sky", "steel"}, "#7fc8ff"},
	{[]string{"dark blue", "deep blue", "congo"}, "#1a1aa6"},
	{[]string{"light green", "lightgreen", "lime", "mint"}, "#9bff6a"},
	{[]string{"dark green", "deep green"}, "#006b1f"},
	{[]string{"turquoise", "turqois", "aqua", "teal", "aquamarine"}, "#20e0c8"},
	{[]string{"cyan"}, "#00ffff"},
	{[]string{"magenta", "fuchsia"}, "#ff00ff"},
	{[]string{"pink", "rose"}, "#ff7ac8"},
	{[]string{"lavender", "lilac"}, "#b48cff"},
	{[]string{"purple", "violet", "indigo"}, "#8a2be2"},
	{[]string{"dark red", "darkred", "deep red"}, "#8b0000"},
	{[]string{"orange"}, "#ff7f00"},
	{[]string{"amber"}, "#ffb000"},
	{[]string{"dark yellow", "darkyellow", "gold"}, "#d4a000"},
	{[]string{"yellow"}, "#ffff00"},
	{[]string{"red"}, "#ff0000"},
	{[]string{"green"}, "#00c000"},
	{[]string{"blue", "bleu"}, "#0030ff"},
}

// GuessColor returns a #rrggbb hint for a color slot name, or "" when unknown.
func GuessColor(name string) string {
	n := strings.ToLower(name)
	for _, c := range namedColors {
		for _, w := range c.words {
			if strings.Contains(n, w) {
				return c.hex
			}
		}
	}
	return ""
}

// GuessRangeKind classifies a range by its name.
func GuessRangeKind(name string, wheel bool) RangeKind {
	n := strings.ToLower(name)
	has := func(words ...string) bool {
		for _, w := range words {
			if strings.Contains(n, w) {
				return true
			}
		}
		return false
	}
	switch {
	case has("strobe", "flash", "pulse", "random"):
		return RangeStrobe
	case has("rotat", "spin", "scroll", "rainbow", "cw", "<<<", ">>>", "shake"):
		return RangeSpin
	case has("closed", "blackout"):
		return RangeClosed
	case has("open") && !wheel:
		return RangeOpen
	case wheel:
		return RangeSlot
	}
	return RangeOther
}

func ParseHex(hex string) (r, g, b int, ok bool) {
	if len(hex) != 7 || hex[0] != '#' {
		return 0, 0, 0, false
	}
	v, err := strconv.ParseUint(hex[1:], 16, 32)
	if err != nil {
		return 0, 0, 0, false
	}
	return int(v >> 16 & 255), int(v >> 8 & 255), int(v & 255), true
}

func Hex(r, g, b int) string { return fmt.Sprintf("#%02x%02x%02x", clamp(r), clamp(g), clamp(b)) }

var unsafeFile = regexp.MustCompile(`[<>:"/\\|?*\x00-\x1f]+`)

// FileName turns free text into a safe file name component.
func FileName(s string) string {
	s = strings.TrimSpace(unsafeFile.ReplaceAllString(s, "_"))
	s = strings.Trim(s, ". ")
	if s == "" {
		return "fixture"
	}
	return s
}
