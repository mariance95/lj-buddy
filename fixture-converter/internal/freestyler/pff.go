package freestyler

import (
	"bytes"
	"errors"
	"fmt"
	"strconv"
)

// Entry is one file inside a .pff package (the .fxt plus its images).
type Entry struct {
	Name string
	Data []byte
}

// ReadPackage splits a .pff: repeated "name\0size\0bytes".
func ReadPackage(data []byte) ([]Entry, error) {
	var out []Entry
	for i := 0; i < len(data); {
		j := bytes.IndexByte(data[i:], 0)
		if j < 0 {
			return nil, errors.New("paquete .pff dañado: falta el nombre de un archivo")
		}
		name := string(data[i : i+j])
		i += j + 1
		k := bytes.IndexByte(data[i:], 0)
		if k < 0 {
			return nil, errors.New("paquete .pff dañado: falta el tamaño de " + name)
		}
		size, err := strconv.Atoi(string(data[i : i+k]))
		if err != nil || size < 0 || i+k+1+size > len(data) {
			return nil, fmt.Errorf("paquete .pff dañado: tamaño inválido para %s", name)
		}
		i += k + 1
		out = append(out, Entry{Name: name, Data: data[i : i+size]})
		i += size
	}
	return out, nil
}

func WritePackage(entries []Entry) []byte {
	var b bytes.Buffer
	for _, e := range entries {
		b.WriteString(e.Name)
		b.WriteByte(0)
		b.WriteString(strconv.Itoa(len(e.Data)))
		b.WriteByte(0)
		b.Write(e.Data)
	}
	return b.Bytes()
}
