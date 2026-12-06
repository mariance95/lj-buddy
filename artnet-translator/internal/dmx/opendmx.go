package dmx

import (
	"context"
	"time"
)

// OpenDMX maneja interfaces sin microcontrolador (Enttec Open DMX USB y
// clones): el PC genera toda la trama DMX512 a 250000 baudios 8N2, y el
// BREAK inicial se produce con la señal de break del puerto serie.
type OpenDMX struct {
	p    Port
	name string
}

// SetName pone el nombre del puerto que aparece en los mensajes de diagnóstico.
func (o *OpenDMX) SetName(name string) { o.name = name }

func NewOpenDMX(p Port) *OpenDMX { return &OpenDMX{p: p} }

func (*OpenDMX) Kind() Kind   { return KindOpenDMX }
func (*OpenDMX) Outputs() int { return 1 }

const (
	openBreak = 1 * time.Millisecond // mínimo DMX512: 88 µs
	// 513 slots x 44 µs = 22,6 ms. Se deja margen para que el chip termine
	// de vaciar su buffer antes del siguiente BREAK (~36 Hz).
	openPeriod = 27 * time.Millisecond
)

func (o *OpenDMX) Run(ctx context.Context, get func(int) Frame, sent func(int)) error {
	buf := make([]byte, 513) // buf[0] = start code 0
	var period, brk, write timing
	var frames, slow, shortWrites, drainErrors int
	var prev time.Time
	report := time.Now().Add(statsEvery)
	Trace("%s Open DMX: transmisión iniciada (BREAK %v, período %v)", o.name, openBreak, openPeriod)
	for ctx.Err() == nil {
		if now := time.Now(); !prev.IsZero() {
			period.add(now.Sub(prev))
			if now.Sub(prev) > 60*time.Millisecond {
				slow++
			}
		}
		prev = time.Now()
		f := get(0)
		copy(buf[1:], f[:])
		breakStart := time.Now()
		if err := o.p.Break(openBreak); err != nil {
			Trace("%s Open DMX: error en BREAK tras %d tramas: %v", o.name, frames, err)
			return err
		}
		brk.add(time.Since(breakStart))
		// El Mark After Break (mín. 12 µs) lo da el propio retardo de la
		// llamada siguiente.
		start := time.Now()
		n, err := o.p.Write(buf)
		if err != nil {
			Trace("%s Open DMX: error al escribir tras %d tramas (%d de %d bytes): %v", o.name, frames, n, len(buf), err)
			return err
		}
		if n != len(buf) {
			shortWrites++
		}
		if err := o.p.Drain(); err != nil {
			drainErrors++
		}
		write.add(time.Since(start))
		frames++
		sent(0)
		if time.Now().After(report) {
			Trace("%s Open DMX: %d tramas en %v | período %s | BREAK %s | envío %s | tramas lentas (>60 ms) %d | escrituras cortas %d | errores de drain %d | canales con valor %d",
				o.name, frames, statsEvery, &period, &brk, &write, slow, shortWrites, drainErrors, activeChannels(f))
			period.reset()
			brk.reset()
			write.reset()
			frames, slow, shortWrites, drainErrors = 0, 0, 0, 0
			report = time.Now().Add(statsEvery)
		}
		if !sleepCtx(ctx, openPeriod-time.Since(start)) {
			break
		}
	}
	return nil
}
