import React from 'react'

export const MAX = 3

export type Props = {
  title: string
  onClose: () => void
}

export function App(props: Props) {
  const label = `count ${props.title} {`
  return <div className="x">Don't {props.title}</div>
}

export const useThing = (id: number): number => {
  const re = /[{]/g
  return id
}

export default class Store extends Base {
  private items: string[] = []

  constructor(name: string) {
    super(name)
  }

  get size(): number {
    return this.items.length
  }

  add = (x: string) => {
    this.items.push(x)
  }

  async load(id: number): Promise<void> {
    await fetch('/x')
  }
}

interface Shape {
  area(): number
}
