package freestyler

import (
	"bytes"
	"encoding/binary"
)

const iconSize = 32

// bmp encodes a 24-bit Windows bitmap; pixel returns the color at (x, y), y from the top.
func bmp(pixel func(x, y int) (r, g, b byte)) []byte {
	rowSize := (iconSize*3 + 3) &^ 3
	imageSize := rowSize * iconSize
	var buf bytes.Buffer
	w := func(v any) { binary.Write(&buf, binary.LittleEndian, v) }
	buf.WriteString("BM")
	w(uint32(54 + imageSize))
	w(uint32(0))
	w(uint32(54))
	w(uint32(40))
	w(int32(iconSize))
	w(int32(iconSize))
	w(uint16(1))
	w(uint16(24))
	w(uint32(0))
	w(uint32(imageSize))
	w(int32(2835))
	w(int32(2835))
	w(uint32(0))
	w(uint32(0))
	row := make([]byte, rowSize)
	for y := iconSize - 1; y >= 0; y-- {
		for x := 0; x < iconSize; x++ {
			r, g, b := pixel(x, y)
			row[x*3], row[x*3+1], row[x*3+2] = b, g, r
		}
		buf.Write(row)
	}
	return buf.Bytes()
}

func inCircle(x, y int, radius float64) bool {
	dx, dy := float64(x)-15.5, float64(y)-15.5
	return dx*dx+dy*dy <= radius*radius
}

func colorIcon(r, g, b int) []byte {
	return bmp(func(x, y int) (byte, byte, byte) {
		if inCircle(x, y, 14) {
			return byte(r), byte(g), byte(b)
		}
		return 0, 0, 0
	})
}

// goboIcon draws a generic pattern; number varies it so slots look different.
func goboIcon(number int) []byte {
	if number == 0 {
		return colorIcon(255, 255, 255)
	}
	spokes := 2 + number%6
	return bmp(func(x, y int) (byte, byte, byte) {
		if !inCircle(x, y, 14) {
			return 0, 0, 0
		}
		dx, dy := x-16, y-16
		band := ((dx*spokes+dy*(number%3+1))/6)&1 == 0
		if band || inCircle(x, y, 3) {
			return 255, 255, 255
		}
		return 40, 40, 40
	})
}

func fixtureIcon() []byte {
	return bmp(func(x, y int) (byte, byte, byte) {
		if x >= 6 && x < 26 && y >= 4 && y < 28 {
			if inCircle(x, y, 7) {
				return 255, 176, 0
			}
			return 60, 60, 60
		}
		return 0, 0, 0
	})
}
