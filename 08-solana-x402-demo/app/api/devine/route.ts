import { NextRequest, NextResponse } from 'next/server'

const FORTUNES = [
  'A bold move you make this week will pay off sooner than you expect.',
  'An old friend holds the key to a new opportunity. Reach out.',
  'Patience is your superpower right now. The right moment is close.',
  'You will find clarity in a place you usually rush through.',
  'A small risk taken today grows into a big reward by the next full moon.',
  'Someone is quietly impressed by your work. Recognition is on its way.',
]

export async function POST(request: NextRequest) {
  const { birthInfo } = await request.json()

  // Mock fortune: picks a canned reading based on the birth info, so the
  // x402 payment flow can be demoed without an AI API key.
  //
  // To use a real AI reading instead, replace this block with a call to an
  // LLM API such as OpenAI's chat completions endpoint:
  //
  //   const response = await fetch('https://api.openai.com/v1/chat/completions', {
  //     method: 'POST',
  //     headers: {
  //       'Content-Type': 'application/json',
  //       Authorization: `Bearer ${process.env.OPENAI_API_KEY}`,
  //     },
  //     body: JSON.stringify({
  //       model: 'gpt-4o-mini',
  //       messages: [
  //         { role: 'system', content: 'You are a fortune teller.' },
  //         { role: 'user', content: `Read my fortune: ${birthInfo}` },
  //       ],
  //       max_tokens: 300,
  //     }),
  //   })
  //   const data = await response.json()
  //   const fortune = data.choices?.[0]?.message?.content ?? 'Error'
  const seed = [...String(birthInfo ?? '')].reduce((sum, ch) => sum + ch.charCodeAt(0), 0)
  const fortune = FORTUNES[seed % FORTUNES.length]

  return NextResponse.json({ fortune })
}
