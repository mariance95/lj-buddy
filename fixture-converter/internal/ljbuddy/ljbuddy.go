// Package ljbuddy is the JSON fixture format of the LJ Buddy console.
package ljbuddy

import (
	"encoding/json"
	"errors"
	"fmt"

	"github.com/mariance95/lj-buddy/fixture-converter/internal/model"
)

const formatName = "lj-buddy-fixture"

type file struct {
	Format  string `json:"format"`
	Version int    `json:"version"`
	model.Fixture
}

func Write(f model.Fixture) ([]byte, error) {
	return json.MarshalIndent(file{Format: formatName, Version: 1, Fixture: f}, "", "  ")
}

func Read(data []byte) (model.Fixture, error) {
	var fl file
	if err := json.Unmarshal(data, &fl); err != nil {
		return model.Fixture{}, fmt.Errorf("JSON inválido: %w", err)
	}
	if fl.Format != formatName {
		return model.Fixture{}, errors.New("el JSON no es un fixture de LJ Buddy")
	}
	if fl.Version > 1 {
		return model.Fixture{}, fmt.Errorf("versión de formato %d no soportada", fl.Version)
	}
	fl.Fixture.Clean()
	return fl.Fixture, nil
}
