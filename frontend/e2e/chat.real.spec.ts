import { expect, test } from '@playwright/test'

const question = 'Quanto é 2 + 2? Responda apenas com o resultado.'

test('smoke real: conversa local, streaming, métricas e persistência', async ({ page, request }, testInfo) => {
  const health = await request.get('/health')
  expect(health.ok(), 'O backend Rust deve estar ativo').toBeTruthy()

  const runtimeResponse = await request.get('/api/runtime/status')
  expect(runtimeResponse.ok(), 'O status do backend deve estar acessível').toBeTruthy()
  const runtime = await runtimeResponse.json() as {
    database: boolean
    ollama: boolean
    model_available: boolean
    model: string
    mode: string
  }
  expect(runtime.database, 'PostgreSQL deve estar ativo').toBe(true)
  expect(runtime.ollama, 'Ollama deve estar ativo').toBe(true)
  expect(runtime.model_available, 'O modelo deve estar instalado no Ollama').toBe(true)
  expect(runtime.model).toBe('qwen3:1.7b')
  expect(runtime.mode).toBe('LOCAL')

  await page.goto('/')
  await expect(page.getByRole('heading', { name: 'Execuções' })).toBeVisible()
  await expect(page.getByText('MODOS DE EXECUÇÃO')).toBeVisible()
  await expect(page.getByText('Ativo', { exact: true })).toBeVisible()
  await expect(page.getByText('qwen3:1.7b').first()).toBeVisible()
  await expect(page.getByText('EM BREVE', { exact: true })).toHaveCount(0)

  const total = page.getByTestId('metric-total')
  await expect(total).toHaveText(/^\d+$/)
  const before = Number(await total.innerText())

  const createdResponse = page.waitForResponse(response => response.url().endsWith('/api/conversations') && response.request().method() === 'POST')
  await page.getByRole('button', { name: /Nova conversa/ }).click()
  const created = await (await createdResponse).json() as { id: string }
  const input = page.getByRole('textbox', { name: 'Mensagem' })
  await expect(input).toBeEnabled()
  await input.fill(question)
  await page.getByRole('button', { name: /Enviar/ }).click()

  await expect(page.getByRole('article', { name: 'Mensagem do usuário' }).getByText(question)).toBeVisible()
  await expect(page.getByRole('article', { name: 'Resposta em geração' })).toBeVisible({ timeout: 30_000 })
  await expect(page.getByRole('status', { name: 'Resposta em geração' })).toBeVisible()

  const answer = page.getByRole('article', { name: 'Resposta do assistente' }).last()
  await expect(answer).toBeVisible({ timeout: 120_000 })
  await expect(answer.getByTestId('assistant-content')).not.toBeEmpty()
  await expect(answer.getByText('LOCAL · qwen3:1.7b')).toBeVisible()
  await answer.getByText('Detalhes da resposta').click()
  await expect(answer.getByText(/Provedor: ollama · Modelo: qwen3:1\.7b/)).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
  await expect(page.getByRole('article', { name: 'Resposta em geração' })).toHaveCount(0)
  await expect(input).toBeEnabled()
  await expect.poll(async () => Number(await total.innerText())).toBeGreaterThan(before)

  await page.screenshot({ path: testInfo.outputPath('chat-local-concluido.png'), fullPage: true })

  await page.reload()
  await expect(page.getByRole('article', { name: 'Mensagem do usuário' }).getByText(question)).toBeVisible()
  const persistedAnswer = page.getByRole('article', { name: 'Resposta do assistente' }).last()
  await expect(persistedAnswer.getByTestId('assistant-content')).not.toBeEmpty()
  await expect(persistedAnswer.getByText('LOCAL · qwen3:1.7b')).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)

  const cleanup = await request.delete(`/api/conversations/${created.id}`)
  expect(cleanup.status(), 'A conversa criada pelo smoke test deve ser removida ao final').toBe(204)
})
