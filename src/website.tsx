import { StrictMode, useEffect, useState, type ReactNode } from "react"
import ReactDOM from "react-dom/client"
import { motion } from "framer-motion"
import {
  ArrowUpRight,
  Brain,
  Check,
  Download,
  FileText,
  Folder,
  Globe2,
  Keyboard,
  Mic2,
  Monitor,
  Moon,
  Play,
  Search,
  ShieldCheck,
  Sun,
  Terminal,
} from "lucide-react"
import { Orb } from "./components/Orb"
import "./Website.css"

const GITHUB_URL = "https://github.com/SehajveerSingh2005/jen"
const RELEASES_URL = "https://github.com/SehajveerSingh2005/jen/releases/latest"
const ORB_COLORS: [string, string] = ["#eaf6ff", "#67e8f9"]

const CAPABILITIES: {
  title: string
  command: string
  body: string
  icon: ReactNode
}[] = [
  {
    title: "Open it",
    command: "open notepad",
    body: "Known Windows apps launch from one clear instruction.",
    icon: <Terminal />,
  },
  {
    title: "Play it",
    command: "play God's Plan by Drake",
    body: "Named songs resolve to YouTube and open in your browser.",
    icon: <Play />,
  },
  {
    title: "Type it",
    command: "type this and press enter",
    body: "Dictation and key presses land in the app you were already using.",
    icon: <FileText />,
  },
  {
    title: "Ask it",
    command: "weather in Chandigarh",
    body: "Knowledge, weather and live questions stay conversational.",
    icon: <Globe2 />,
  },
  {
    title: "Move it",
    command: "minimize Chrome",
    body: "Focus, minimize, maximize or close windows without hunting.",
    icon: <Monitor />,
  },
  {
    title: "Remember it",
    command: "remember I prefer dark mode",
    body: "Facts are stored only when you explicitly ask Jen to remember them.",
    icon: <Brain />,
  },
]

function Github({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
    >
      <path d="M9 19c-5 1.5-5-2.5-7-3m14 6v-3.87a3.37 3.37 0 0 0-.94-2.61c3.14-.35 6.44-1.54 6.44-7A5.44 5.44 0 0 0 20 4.77 5.07 5.07 0 0 0 19.91 1S18.73.65 16 2.48a13.38 13.38 0 0 0-7 0C6.27.65 5.09 1 5.09 1A5.07 5.07 0 0 0 5 4.77a5.44 5.44 0 0 0-1.5 3.78c0 5.42 3.3 6.61 6.44 7A3.37 3.37 0 0 0 9 18.13V22" />
    </svg>
  )
}

function Website() {
  const [downloadUrl, setDownloadUrl] = useState(RELEASES_URL)
  const [version, setVersion] = useState("")
  const [theme, setTheme] = useState<"light" | "dark">(() => {
    if (typeof window === "undefined") return "light"
    const saved = localStorage.getItem("theme")
    if (saved === "light" || saved === "dark") return saved
    return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light"
  })

  useEffect(() => {
    const root = document.documentElement
    root.classList.toggle("dark", theme === "dark")
    localStorage.setItem("theme", theme)
  }, [theme])

  useEffect(() => {
    fetch("https://api.github.com/repos/SehajveerSingh2005/jen/releases/latest")
      .then((response) => response.json())
      .then((data) => {
        // Only link a native Jen installer. The old Tauri beta assets live on
        // the same releases page and must not be presented as this download.
        const installer = data?.assets?.find(
          (asset: { name: string }) =>
            /^Jen-Setup-.*\.exe$/i.test(asset.name) || /^Jen-.*\.msi$/i.test(asset.name)
        )
        if (installer?.browser_download_url) {
          setDownloadUrl(installer.browser_download_url)
          if (data.tag_name) setVersion(data.tag_name)
        }
      })
      .catch(() => {
        // The releases page is the honest fallback before the first native release.
      })
  }, [])

  return (
    <div className="site-shell">
      <div className="site-grid" aria-hidden="true" />

      <nav className="site-nav">
        <a href="#top" className="brand" aria-label="Jen home">
          <img src={`${import.meta.env.BASE_URL}logo.png`} alt="" className="brand-mark" />
          <span>jen</span>
        </a>

        <div className="nav-links">
          <a href="#capabilities">Capabilities</a>
          <a href="#desktop">Desktop</a>
          <a href="#privacy">Privacy</a>
          <a href={`${GITHUB_URL}/releases`} target="_blank" rel="noreferrer">
            Releases <ArrowUpRight />
          </a>
        </div>

        <div className="nav-actions">
          <button
            type="button"
            className="icon-button"
            onClick={() => setTheme(theme === "light" ? "dark" : "light")}
            aria-label={`Switch to ${theme === "light" ? "dark" : "light"} theme`}
          >
            {theme === "light" ? <Moon /> : <Sun />}
          </button>
          <a href="#download" className="button button-small">
            Download
          </a>
        </div>
      </nav>

      <main id="top">
        <section className="hero section-wrap">
          <motion.div
            className="hero-copy"
            initial={{ opacity: 0, y: 18 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.7, ease: [0.22, 1, 0.36, 1] }}
          >
            <p className="eyebrow">Native for Windows</p>
            <h1 className="hero-title">
              Jen<span>.</span>
            </h1>
            <p className="hero-lede">
              Say what you need. Jen opens it, finds it, plays it, or types it — without taking
              over your screen.
            </p>
            <div className="hero-actions">
              <a href={downloadUrl} className="button">
                <Download />
                Download for Windows
              </a>
              <a href={GITHUB_URL} target="_blank" rel="noreferrer" className="button button-quiet">
                <Github />
                View source
              </a>
            </div>
            <p className="hero-note">
              {version ? `${version} · ` : "Native preview · "}Windows 10/11 · 64-bit · models
              download on first launch
            </p>
          </motion.div>

          <motion.div
            className="hero-orb"
            initial={{ opacity: 0, scale: 0.94 }}
            animate={{ opacity: 1, scale: 1 }}
            transition={{ duration: 0.9, delay: 0.15, ease: [0.22, 1, 0.36, 1] }}
          >
            <Orb agentState="listening" colors={ORB_COLORS} />
            <div className="orb-caption">
              <span className="live-dot" />
              hey jen · listening locally
            </div>
          </motion.div>
        </section>

        <div className="proof-strip section-wrap">
          <span>Hey Jen</span>
          <span>Ctrl + Shift + R</span>
          <span>Lives in the tray</span>
          <span>Local by default</span>
        </div>

        <section id="capabilities" className="section-wrap section">
          <div className="section-heading">
            <p className="eyebrow">Capabilities</p>
            <h2>One sentence. Then it&apos;s done.</h2>
            <p>
              Common commands skip the model entirely. The local assistant handles the rest, with
              tools bounded so a casual sentence never turns into a runaway workflow.
            </p>
          </div>

          <div className="capability-grid">
            {CAPABILITIES.map((capability) => (
              <article key={capability.title} className="capability-card">
                <div className="capability-icon">{capability.icon}</div>
                <h3>{capability.title}</h3>
                <code>{capability.command}</code>
                <p>{capability.body}</p>
              </article>
            ))}
          </div>
        </section>

        <section id="voice" className="section-wrap section split-section">
          <div className="section-heading section-heading-left">
            <p className="eyebrow">Conversation</p>
            <h2>Say it, or press it.</h2>
            <p>
              Start with the wake word, the global shortcut, or the composer. Follow-ups keep the
              thread without making you repeat the wake word.
            </p>
            <div className="shortcut-list">
              <div>
                <Mic2 />
                <span>
                  <strong>Hey Jen</strong>
                  <small>local wake word</small>
                </span>
              </div>
              <div>
                <Keyboard />
                <span>
                  <strong>Ctrl + Shift + R</strong>
                  <small>global shortcut</small>
                </span>
              </div>
            </div>
          </div>

          <div className="conversation-panel">
            <div className="conversation-top">
              <span>conversation</span>
              <span className="live-dot" />
            </div>
            <div className="chat-line chat-user">how&apos;s the weather in chd?</div>
            <div className="chat-line chat-jen">
              Clear and cool in Chandigarh. Around 19° with a light breeze.
            </div>
            <div className="chat-line chat-user">and in Delhi?</div>
            <div className="chat-line chat-jen">
              Warmer in Delhi — about 27° and hazy this evening.
            </div>
            <div className="listening-bar">
              <span className="listening-orb">
                <Orb agentState="listening" colors={ORB_COLORS} />
              </span>
              listening for a follow-up
              <span className="listening-dots">···</span>
            </div>
          </div>
        </section>

        <section id="desktop" className="section-wrap section">
          <div className="section-heading">
            <p className="eyebrow">On your desktop</p>
            <h2>No new workspace.</h2>
            <p>
              Jen works where the work already is. It acts in your apps, then gets out of the way.
            </p>
          </div>
          <DesktopSim />
        </section>

        <section id="privacy" className="section-wrap section">
          <div className="section-heading">
            <p className="eyebrow">Privacy</p>
            <h2>Local by default. Online by choice.</h2>
          </div>
          <div className="principle-grid">
            <article>
              <ShieldCheck />
              <h3>Your voice stays here</h3>
              <p>
                Local Whisper transcribes on your PC. Recordings are not saved, and background wake
                audio never leaves the machine.
              </p>
            </article>
            <article>
              <Monitor />
              <h3>Your data stays yours</h3>
              <p>
                The local model, memory and settings live in your Windows user profile. No account
                is required.
              </p>
            </article>
            <article>
              <Globe2 />
              <h3>Online is explicit</h3>
              <p>
                Online speech is an opt-in mode. When selected, recordings go to Google and reply
                text goes to Microsoft; local AI and memory stay local.
              </p>
            </article>
          </div>
        </section>

        <section className="section-wrap section native-section">
          <div className="native-copy">
            <p className="eyebrow">Under the hood</p>
            <h2>Native, not a web app.</h2>
            <p>
              A Rust shell and a small local assistant. No WebView, no browser tab, no permanent
              window in your taskbar.
            </p>
          </div>
          <div className="native-specs">
            <div>
              <strong>Rust + Rune</strong>
              <span>native glass panel</span>
            </div>
            <div>
              <strong>Tray first</strong>
              <span>closes to the tray</span>
            </div>
            <div>
              <strong>Local model</strong>
              <span>first-run setup</span>
            </div>
            <div>
              <strong>One shortcut</strong>
              <span>works from anywhere</span>
            </div>
          </div>
        </section>

        <section id="download" className="section-wrap section download-section">
          <div className="download-panel">
            <div>
              <p className="eyebrow">Windows 10/11 · 64-bit</p>
              <h2>Ready when you are.</h2>
              <p>
                Install the shell once. Jen downloads the model, speech components and runtime when
                it needs them.
              </p>
            </div>
            <div className="download-actions">
              <a href={downloadUrl} className="button">
                <Download />
                Download
              </a>
              <a href={GITHUB_URL} target="_blank" rel="noreferrer" className="button button-quiet">
                <Github />
                GitHub
              </a>
            </div>
          </div>
        </section>
      </main>

      <footer className="site-footer section-wrap">
        <div className="brand">
          <img src={`${import.meta.env.BASE_URL}logo.png`} alt="" className="brand-mark" />
          <span>jen</span>
        </div>
        <p>Windows native preview · built by Sehajveer Singh</p>
        <div className="footer-links">
          <a href={`${GITHUB_URL}/releases`} target="_blank" rel="noreferrer">
            Releases
          </a>
          <a href={GITHUB_URL} target="_blank" rel="noreferrer">
            GitHub
          </a>
        </div>
      </footer>
    </div>
  )
}

function DesktopSim() {
  return (
    <div className="desktop-scene" role="img" aria-label="Jen typing a list in Notepad on a Windows desktop">
      <div className="desktop-wallpaper" />
      <div className="desktop-label">Jen · Windows</div>

      <div className="notepad-window">
        <div className="window-bar">
          <div className="window-title">
            <FileText />
            Untitled - Notepad
          </div>
          <div className="window-controls" aria-hidden="true">
            <span className="minimize" />
            <span className="maximize" />
            <span className="close" />
          </div>
        </div>
        <div className="notepad-body">
          <p>tomorrow</p>
          <p>— send the invoice</p>
          <p>— book the 9:30 call</p>
          <p>— pick up the package</p>
          <span className="caret" />
        </div>
      </div>

      <div className="jen-command">
        <div className="command-orb">
          <Orb agentState="talking" colors={ORB_COLORS} />
        </div>
        <div className="command-copy">
          <span>hey jen</span>
          <strong>type tomorrow&apos;s list in notepad</strong>
        </div>
        <span className="command-done">
          <Check />
          done
        </span>
      </div>

      <div className="desktop-toast">
        <Check />
        Notepad is ready
      </div>

      <div className="taskbar">
        <div className="start-mark" aria-hidden="true">
          <i />
          <i />
          <i />
          <i />
        </div>
        <div className="taskbar-search">
          <Search />
          <span>Search</span>
        </div>
        <div className="taskbar-apps" aria-hidden="true">
          <FileText />
          <Folder />
          <Globe2 />
        </div>
        <div className="taskbar-clock">
          <strong>9:41 AM</strong>
          <span>12/07/2026</span>
        </div>
      </div>
    </div>
  )
}

const rootElement = document.getElementById("root")
if (rootElement) {
  ReactDOM.createRoot(rootElement).render(
    <StrictMode>
      <Website />
    </StrictMode>
  )
}
