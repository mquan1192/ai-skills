package sample

import "log"

// Flagged: nothing in this function can stop the goroutine or wait for it.
func StartFlush(flush func() error) {
	go func() {
		for {
			if err := flush(); err != nil {
				log.Print(err)
			}
		}
	}()
}

type Cache struct{ items map[string]string }

func (c *Cache) sweep() { clear(c.items) }

// Flagged: a method value started with no owner.
func (c *Cache) Start() {
	go c.sweep()
}
