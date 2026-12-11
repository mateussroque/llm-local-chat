import { describe, expect, it } from 'vitest'
import { parseSseStream } from './sse'

describe('SSE parser', () => {
  it('handles events split across network chunks', async () => {
    const chunks = ['event: delta\ndata: {"text":"Ol', 'á"}\n\nevent: done\ndata: {}\n\n']
    const stream = new ReadableStream<Uint8Array>({
      start(controller) { chunks.forEach(chunk => controller.enqueue(new TextEncoder().encode(chunk))); controller.close() },
    })
    const events = []
    for await (const event of parseSseStream(stream)) events.push(event)
    expect(events).toEqual([{ event: 'delta', data: '{"text":"Olá"}' }, { event: 'done', data: '{}' }])
  })
})

