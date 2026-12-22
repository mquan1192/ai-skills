package sample

import (
	"context"
	"fmt"
	"os"
	"sync"
	"time"
)

// SaveChecked writes every value to the file at path and reports a failed close.
func (s *Store) SaveChecked(path string) (err error) {
	f, err := os.Create(path)
	if err != nil {
		return fmt.Errorf("create %s: %w", path, err)
	}
	defer func() {
		if cerr := f.Close(); cerr != nil && err == nil {
			err = fmt.Errorf("close %s: %w", path, cerr)
		}
	}()
	for k, v := range s.values {
		if _, err := fmt.Fprintf(f, "%s=%s\n", k, v); err != nil {
			return fmt.Errorf("write %s: %w", path, err)
		}
	}
	return nil
}

// FetchChecked asks load for the value of key and gives up after one second.
func FetchChecked(parent context.Context, key string, load func(context.Context, string) (string, error)) (string, error) {
	ctx, cancel := context.WithTimeout(parent, time.Second)
	defer cancel()
	return load(ctx, key)
}

// SizesChecked returns the size of each file, measured in parallel, and the first error.
func SizesChecked(paths []string) ([]int64, error) {
	sizes := make([]int64, len(paths))
	errs := make([]error, len(paths))
	var wg sync.WaitGroup
	for i, p := range paths {
		wg.Add(1)
		go func(i int, p string) {
			defer wg.Done()
			sizes[i], errs[i] = Size(p)
		}(i, p)
	}
	wg.Wait()
	for _, err := range errs {
		if err != nil {
			return nil, err
		}
	}
	return sizes, nil
}
