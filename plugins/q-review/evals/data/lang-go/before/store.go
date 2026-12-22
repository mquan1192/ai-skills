// Package sample is the Go sample of the axis L review eval: a small file-backed store.
package sample

import (
	"errors"
	"fmt"
	"os"
)

// ErrNotFound reports a missing key.
var ErrNotFound = errors.New("key not found")

// Store keeps values by key.
type Store struct {
	values map[string]string
}

// Get returns the value of key.
func (s *Store) Get(key string) (string, error) {
	v, ok := s.values[key]
	if !ok {
		return "", fmt.Errorf("get %q: %w", key, ErrNotFound)
	}
	return v, nil
}

// Size returns the size of the file at path.
func Size(path string) (int64, error) {
	info, err := os.Stat(path)
	if err != nil {
		return 0, fmt.Errorf("stat %s: %w", path, err)
	}
	return info.Size(), nil
}
