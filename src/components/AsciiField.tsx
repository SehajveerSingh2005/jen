import { useMemo } from "react";

const RAMP = [" ", ".", ":", "·", "+", "×"];

/**
 * A quiet ASCII field used behind the app panels. It is generated once, so it
 * costs nothing on scroll and never competes with the orb's animation.
 */
export function AsciiField({ className = "" }: { className?: string }) {
  const field = useMemo(() => {
    const rows = 90;
    const cols = 240;
    return Array.from({ length: rows }, (_, y) =>
      Array.from({ length: cols }, (_, x) => {
        const wave =
          Math.sin(x * 0.18 + y * 0.1) +
          Math.cos(x * 0.065 - y * 0.22) +
          Math.sin((x + y) * 0.05);
        const index = Math.max(
          0,
          Math.min(RAMP.length - 1, Math.floor((wave + 2.5) * 1.05))
        );
        return RAMP[index];
      }).join("")
    ).join("\n");
  }, []);

  return (
    <pre className={`ascii-field ${className}`} aria-hidden="true">
      {field}
    </pre>
  );
}
