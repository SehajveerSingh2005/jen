import { useEffect, useRef } from "react";

/**
 * A very quiet, fixed dot field behind the whole site. It borrows the orb's
 * liquid matrix language without competing with the content.
 */
export function AmbientDots() {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    let frame = 0;
    let width = 0;
    let height = 0;
    let dpr = 1;

    const resize = () => {
      dpr = Math.min(2, window.devicePixelRatio || 1);
      width = window.innerWidth;
      height = window.innerHeight;
      canvas.width = Math.floor(width * dpr);
      canvas.height = Math.floor(height * dpr);
      canvas.style.width = `${width}px`;
      canvas.style.height = `${height}px`;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };

    const paint = (now: number) => {
      ctx.clearRect(0, 0, width, height);
      const dark = document.documentElement.classList.contains("dark");
      const colour = dark ? "255, 255, 255" : "0, 0, 0";
      const time = reduced ? 0 : now * 0.00008;
      const spacing = 30;

      for (let y = spacing * 0.5; y < height + spacing; y += spacing) {
        for (let x = spacing * 0.5; x < width + spacing; x += spacing) {
          const nx = x * 0.012;
          const ny = y * 0.016;
          const wave =
            Math.sin(nx + time * 1.8) +
            Math.cos(ny - time * 1.4) +
            Math.sin((nx + ny) * 0.7 + time);
          const dx = Math.sin(ny + time * 1.1) * 2.2;
          const dy = Math.cos(nx - time * 0.9) * 2.2;
          const alpha = (dark ? 0.028 : 0.026) + ((wave + 3) / 6) * (dark ? 0.032 : 0.026);
          const size = 1 + ((wave + 3) / 6) * 0.9;

          ctx.fillStyle = `rgba(${colour}, ${alpha})`;
          ctx.fillRect(x + dx, y + dy, size, size);
        }
      }
    };

    let last = 0;
    const loop = (now: number) => {
      if (now - last > 42) {
        paint(now);
        last = now;
      }
      frame = requestAnimationFrame(loop);
    };

    resize();
    paint(performance.now());
    window.addEventListener("resize", resize);
    if (!reduced) frame = requestAnimationFrame(loop);

    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", resize);
    };
  }, []);

  return (
    <canvas
      ref={ref}
      aria-hidden="true"
      className="ambient-dots"
    />
  );
}
