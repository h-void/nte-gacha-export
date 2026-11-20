import { useCallback, useState } from 'react'

export interface ExtractedKeyframe {
  timestampSec: number
  width: number
  height: number
  dataUrl: string
}

/**
 * Extracts stable page keyframes from an offline screen recording using native
 * WebView `<video>` + `<canvas>` decoding (zero bundled ffmpeg).
 */
export function useVideoKeyframeExtractor() {
  const [extracting, setExtracting] = useState(false)
  const [progress, setProgress] = useState(0)
  const [frames, setFrames] = useState<ExtractedKeyframe[]>([])

  const extractFromFile = useCallback(async (file: File) => {
    setExtracting(true)
    setProgress(0)
    setFrames([])

    const objectUrl = URL.createObjectURL(file)
    try {
      const video = document.createElement('video')
      video.src = objectUrl
      video.muted = true
      video.playsInline = true
      video.preload = 'auto'

      await new Promise<void>((resolve, reject) => {
        video.onloadedmetadata = () => resolve()
        video.onerror = () => reject(new Error('Failed to decode video metadata'))
      })

      const duration = video.duration
      if (!Number.isFinite(duration) || duration <= 0) {
        return []
      }

      const sampleW = 320
      const sampleH = 180
      const probeCanvas = document.createElement('canvas')
      probeCanvas.width = sampleW
      probeCanvas.height = sampleH
      const probeCtx = probeCanvas.getContext('2d', { willReadFrequently: true })

      const fullCanvas = document.createElement('canvas')
      fullCanvas.width = video.videoWidth
      fullCanvas.height = video.videoHeight
      const fullCtx = fullCanvas.getContext('2d')

      if (!probeCtx || !fullCtx) {
        return []
      }

      const stepSec = 0.25
      const stableMadThreshold = 2.5
      const newPageMadThreshold = 6.0

      const grayscale = (ctx: CanvasRenderingContext2D): Uint8Array => {
        const img = ctx.getImageData(
          Math.floor(sampleW * 0.18),
          Math.floor(sampleH * 0.42),
          Math.floor(sampleW * 0.65),
          Math.floor(sampleH * 0.37),
        ).data
        const out = new Uint8Array(img.length / 4)
        for (let i = 0, j = 0; i < img.length; i += 4, j++) {
          out[j] = (img[i] * 77 + img[i + 1] * 150 + img[i + 2] * 29) >> 8
        }
        return out
      }

      const mad = (a: Uint8Array, b: Uint8Array): number => {
        let sum = 0
        for (let i = 0; i < a.length; i++) {
          sum += Math.abs(a[i] - b[i])
        }
        return sum / Math.max(1, a.length)
      }

      const extracted: ExtractedKeyframe[] = []
      let prevGray: Uint8Array | null = null
      let lastEmittedGray: Uint8Array | null = null

      for (let t = 0; t <= duration; t += stepSec) {
        await new Promise<void>((resolve) => {
          video.onseeked = () => resolve()
          video.currentTime = Math.min(t, duration)
        })

        probeCtx.drawImage(video, 0, 0, sampleW, sampleH)
        const curr = grayscale(probeCtx)

        const isStable = prevGray !== null && mad(prevGray, curr) < stableMadThreshold
        const isDistinct =
          lastEmittedGray === null || mad(lastEmittedGray, curr) > newPageMadThreshold

        if (isStable && isDistinct) {
          fullCtx.drawImage(video, 0, 0, fullCanvas.width, fullCanvas.height)
          extracted.push({
            timestampSec: Number(t.toFixed(2)),
            width: fullCanvas.width,
            height: fullCanvas.height,
            dataUrl: fullCanvas.toDataURL('image/png'),
          })
          lastEmittedGray = curr
        }

        prevGray = curr
        setProgress(Math.min(100, Math.round((t / duration) * 100)))
      }

      setFrames(extracted)
      return extracted
    } finally {
      URL.revokeObjectURL(objectUrl)
      setExtracting(false)
      setProgress(100)
    }
  }, [])

  return { extracting, progress, frames, extractFromFile }
}
