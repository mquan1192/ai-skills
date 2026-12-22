package sample

import (
	"context"
	"sync"
	"time"
)

// Not flagged: the context stops the goroutine and the WaitGroup waits for it.
func StartFlush(ctx context.Context, wg *sync.WaitGroup, flush func() error) {
	wg.Add(1)
	go func() {
		defer wg.Done()
		t := time.NewTicker(time.Second)
		defer t.Stop()
		for {
			select {
			case <-ctx.Done():
				return
			case <-t.C:
				// "go func" in a string and the comment "go run()" are not code
				_ = flush() // the next tick tries again
			}
		}
	}()
}

// Not flagged: no go statement; the words "go" and "goto" alone do not count.
func Label(go_ bool) string {
	if go_ {
		return "go ahead"
	}
	return "stop"
}
