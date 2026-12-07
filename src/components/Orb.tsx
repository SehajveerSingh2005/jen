"use client"

import { useEffect, useRef, type RefObject } from "react"

export type AgentState = null | "thinking" | "listening" | "talking"

type OrbProps = {
  colors?: [string, string]
  colorsRef?: RefObject<[string, string]>
  resizeDebounce?: number
  seed?: number
  agentState?: AgentState
  volumeMode?: "auto" | "manual"
  manualInput?: number
  manualOutput?: number
  inputVolumeRef?: RefObject<number>
  outputVolumeRef?: RefObject<number>
  getInputVolume?: () => number
  getOutputVolume?: () => number
  className?: string
}

type Rgb = [number, number, number]

const DEFAULT_COLORS: [string, string] = ["#eaf6ff", "#67e8f9"]
const GRID = 37

/**
 * Jen's liquid-ink orb, rendered as a dot matrix.
 *
 * This is deliberately not a metallic WebGL ball: the native shell uses a
 * dark liquid face with a lit matrix, so the site uses the same language.
 * Listening draws inward waves, speaking draws outward waves, and thinking
 * breathes towards the centre without rotating the whole field.
 */
export function Orb({
  colors = DEFAULT_COLORS,
  agentState = null,
  className,
}: OrbProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null)
  const stateRef = useRef<AgentState>(agentState)
  const colorsRef = useRef<[string, string]>(colors)

  useEffect(() => {
    stateRef.current = agentState
  }, [agentState])

  useEffect(() => {
    colorsRef.current = colors
  }, [colors])

  useEffect(() => {
    const canvas = canvasRef.current
    if (!canvas) return
    const context = canvas.getContext("2d")
    if (!context) return

    let width = 0
    let height = 0
    let dpr = 1
    let frame = 0
    const started = performance.now()
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches

    const resize = () => {
      const rect = canvas.getBoundingClientRect()
      width = Math.max(1, rect.width)
      height = Math.max(1, rect.height)
      dpr = Math.min(2, window.devicePixelRatio || 1)
      canvas.width = Math.max(1, Math.floor(width * dpr))
      canvas.height = Math.max(1, Math.floor(height * dpr))
      context.setTransform(dpr, 0, 0, dpr, 0, 0)
    }

    const observer = new ResizeObserver(resize)
    observer.observe(canvas)
    resize()

    const render = (now: number) => {
      if (width <= 1 || height <= 1) {
        frame = requestAnimationFrame(render)
        return
      }
      const t = reduced ? 1.2 : (now - started) / 1000
      drawOrb(context, width, height, t, stateRef.current, colorsRef.current)
      frame = requestAnimationFrame(render)
    }

    drawOrb(context, width, height, 1.2, stateRef.current, colorsRef.current)
    if (!reduced) frame = requestAnimationFrame(render)

    return () => {
      cancelAnimationFrame(frame)
      observer.disconnect()
    }
  }, [])

  return (
    <canvas
      ref={canvasRef}
      className={className}
      role="img"
      aria-label="Jen liquid ink orb"
      style={{ display: "block", width: "100%", height: "100%", pointerEvents: "none" }}
    />
  )
}

function drawOrb(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  t: number,
  state: AgentState,
  colors: [string, string]
) {
  ctx.clearRect(0, 0, width, height)
  const cx = width / 2
  const cy = height / 2
  const radius = Math.min(width, height) * 0.445
  const light = hexToRgb(colors[0])
  const accent = hexToRgb(colors[1])
  const level =
    state === "listening"
      ? 0.52 + Math.sin(t * 3.4) * 0.22
      : state === "talking"
        ? 0.58 + Math.sin(t * 4.7) * 0.2
        : 0.24 + Math.sin(t * 1.2) * 0.04

  // Soft halo; the matrix itself stays crisp.
  const halo = ctx.createRadialGradient(cx, cy, radius * 0.35, cx, cy, radius * 1.5)
  halo.addColorStop(0, rgba(accent, 0.1))
  halo.addColorStop(0.55, rgba(accent, 0.03))
  halo.addColorStop(1, rgba(accent, 0))
  ctx.fillStyle = halo
  ctx.fillRect(0, 0, width, height)

  ctx.save()
  ctx.beginPath()
  ctx.arc(cx, cy, radius, 0, Math.PI * 2)
  ctx.clip()

  const face = ctx.createRadialGradient(cx, cy, radius * 0.08, cx, cy, radius)
  face.addColorStop(0, "#0a1016")
  face.addColorStop(0.72, "#070b10")
  face.addColorStop(1, "#030608")
  ctx.fillStyle = face
  ctx.fillRect(cx - radius, cy - radius, radius * 2, radius * 2)

  const bloom = ctx.createRadialGradient(cx, cy, 0, cx, cy, radius * 0.88)
  bloom.addColorStop(0, rgba(accent, 0.1))
  bloom.addColorStop(0.55, rgba(accent, 0.035))
  bloom.addColorStop(1, rgba(accent, 0))
  ctx.fillStyle = bloom
  ctx.fillRect(cx - radius, cy - radius, radius * 2, radius * 2)

  const cell = (radius * 2) / GRID
  const dot = Math.max(1, cell * 0.5)

  for (let row = 0; row < GRID; row += 1) {
    for (let col = 0; col < GRID; col += 1) {
      const x = (col + 0.5) / GRID
      const y = (row + 0.5) / GRID
      const nx = x * 2 - 1
      const ny = y * 2 - 1
      const distance = Math.hypot(nx, ny)
      if (distance > 0.995) continue

      const angle = Math.atan2(ny, nx)
      const flow =
        Math.sin(nx * 4.1 + t * 0.62 + Math.sin(ny * 3.4 - t * 0.4) * 1.25) * 0.34 +
        Math.sin(ny * 5.2 - t * 0.5 + Math.cos(nx * 2.6 + t * 0.3) * 0.9) * 0.25 +
        Math.sin(angle * 3 + t * 0.45 + distance * 6.2) * 0.22

      let wave = 0
      if (state === "listening") {
        wave = Math.sin(distance * 17 + t * 5.2) * (0.06 + level * 0.16) * (1 - distance * 0.55)
      } else if (state === "talking") {
        wave = Math.sin(distance * 17 - t * 6.4) * (0.08 + level * 0.2) * (1 - distance * 0.55)
      } else if (state === "thinking") {
        wave = Math.sin(t * 1.9 - distance * 5.2) * 0.035
      }

      const centre = Math.max(0, 1 - distance * 1.08)
      const edge = 1 - smoothstep(0.68, 1, distance)
      const value = Math.max(0, Math.min(1, 0.34 + flow * 0.9 + wave + centre * 0.46))
      const alpha = Math.pow(value, 1.25) * edge
      if (alpha < 0.028) continue

      const mix = Math.max(0, Math.min(1, (value - 0.18) / 0.7))
      const colour = mixRgb(light, accent, mix)
      ctx.fillStyle = rgba(colour, alpha)
      const px = cx + (x * 2 - 1) * radius
      const py = cy + (y * 2 - 1) * radius
      ctx.fillRect(px - dot / 2, py - dot / 2, dot, dot)
    }
  }

  // A restrained rim; no coloured orbit rings.
  const rim = ctx.createRadialGradient(cx, cy, radius * 0.82, cx, cy, radius)
  rim.addColorStop(0, rgba(accent, 0))
  rim.addColorStop(0.78, rgba(accent, 0.04))
  rim.addColorStop(1, rgba(accent, 0.14))
  ctx.fillStyle = rim
  ctx.fillRect(cx - radius, cy - radius, radius * 2, radius * 2)

  ctx.restore()
}

function smoothstep(min: number, max: number, value: number) {
  const q = Math.max(0, Math.min(1, (value - min) / (max - min)))
  return q * q * (3 - 2 * q)
}

function mixRgb(a: Rgb, b: Rgb, amount: number): Rgb {
  return [
    Math.round(a[0] + (b[0] - a[0]) * amount),
    Math.round(a[1] + (b[1] - a[1]) * amount),
    Math.round(a[2] + (b[2] - a[2]) * amount),
  ]
}

function rgba(colour: Rgb, alpha: number) {
  return `rgba(${colour[0]}, ${colour[1]}, ${colour[2]}, ${Math.max(0, Math.min(1, alpha))})`
}

function hexToRgb(hex: string): Rgb {
  const clean = hex.replace("#", "")
  const value = Number.parseInt(
    clean.length === 3
      ? clean
          .split("")
          .map((char) => char + char)
          .join("")
      : clean,
    16
  )
  if (!Number.isFinite(value)) return [234, 246, 255]
  return [(value >> 16) & 255, (value >> 8) & 255, value & 255]
}
