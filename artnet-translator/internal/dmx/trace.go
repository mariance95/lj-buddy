package dmx

import (
	"fmt"
	"time"
)

// Trace recibe los mensajes de diagnóstico de los drivers. El motor lo conecta al registro.
var Trace = func(format string, args ...any) {}

const statsEvery = 5 * time.Second

// timing acumula duraciones para informar mínimo, media y máximo.
type timing struct {
	n        int
	sum, max time.Duration
	min      time.Duration
}

func (t *timing) add(d time.Duration) {
	if t.n == 0 || d < t.min {
		t.min = d
	}
	if d > t.max {
		t.max = d
	}
	t.sum += d
	t.n++
}

func (t *timing) reset() { *t = timing{} }

func (t *timing) String() string {
	if t.n == 0 {
		return "-"
	}
	ms := func(d time.Duration) float64 { return float64(d) / float64(time.Millisecond) }
	return fmt.Sprintf("%.2f/%.2f/%.2f ms", ms(t.min), ms(t.sum)/float64(t.n), ms(t.max))
}

func hexPreview(b []byte) string {
	const limit = 48
	if len(b) > limit {
		return fmt.Sprintf("% x … (%d bytes)", b[:limit], len(b))
	}
	return fmt.Sprintf("% x", b)
}

func activeChannels(f Frame) int {
	n := 0
	for _, v := range f {
		if v != 0 {
			n++
		}
	}
	return n
}
