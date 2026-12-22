// Package sample is the Go sample of the axis L review eval: a small file-backed store.
package sample

import (
	"context"
	"errors"
	"fmt"
	"os"
	"sync"
	"time"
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

// GetOr returns the value of key, or def when the key is missing.
func (s *Store) GetOr(key, def string) (string, error) {
	v, err := s.Get(key)
	if err == ErrNotFound {
		return def, nil
	}
	return v, err
}

// Save writes every value to the file at path.
func (s *Store) Save(path string) error {
	f, err := os.Create(path)
	if err != nil {
		return fmt.Errorf("create %s: %w", path, err)
	}
	defer f.Close()
	for k, v := range s.values {
		if _, err := fmt.Fprintf(f, "%s=%s\n", k, v); err != nil {
			return fmt.Errorf("write %s: %w", path, err)
		}
	}
	return nil
}

// Fetch asks load for the value of key and gives up after one second.
func Fetch(parent context.Context, key string, load func(context.Context, string) (string, error)) (string, error) {
	ctx, _ := context.WithTimeout(parent, time.Second)
	return load(ctx, key)
}

// Sizes returns the size of each file, measured in parallel.
func Sizes(paths []string) []int64 {
	sizes := make([]int64, len(paths))
	var wg sync.WaitGroup
	for i, p := range paths {
		i, p := i, p
		go func() {
			wg.Add(1)
			defer wg.Done()
			sizes[i], _ = Size(p)
		}()
	}
	wg.Wait()
	return sizes
}

// Watch prints the size of the file at path every second.
func Watch(path string) {
	go func() {
		for {
			n, err := Size(path)
			fmt.Println(n, err)
			time.Sleep(time.Second)
		}
	}()
}
