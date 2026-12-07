import React, { useState, useEffect, Suspense, useRef } from "react";
import ReactDOM from "react-dom/client";
import { motion, AnimatePresence, useScroll, useTransform } from "framer-motion";
import { Orb, AgentState } from "./components/Orb";
import { AsciiField } from "./components/AsciiField";
import { 
  Play, 
  Pause,
  SkipBack, 
  SkipForward, 
  Search,
  Monitor,
  FileText,
  Folder,
  Globe2,
  Check,
  Volume2,
  Mic2,
  ListMusic,
  Radio,
  Compass,
  ArrowLeft,
  History,
  Sun,
  Moon
} from "lucide-react";
import "./Website.css";

const Github = ({ className }: { className?: string }) => (
  <svg 
    viewBox="0 0 24 24" 
    fill="none" 
    stroke="currentColor" 
    strokeWidth="2" 
    strokeLinecap="round" 
    strokeLinejoin="round" 
    className={className}
  >
    <path d="M9 19c-5 1.5-5-2.5-7-3m14 6v-3.87a3.37 3.37 0 0 0-.94-2.61c3.14-.35 6.44-1.54 6.44-7A5.44 5.44 0 0 0 20 4.77 5.07 5.07 0 0 0 19.91 1S18.73.65 16 2.48a13.38 13.38 0 0 0-7 0C6.27.65 5.09 1 5.09 1A5.07 5.07 0 0 0 5 4.77a5.44 5.44 0 0 0-1.5 3.78c0 5.42 3.3 6.61 6.44 7A3.37 3.37 0 0 0 9 18.13V22" />
  </svg>
);

function AppPanel({
  state,
  children,
  className = "",
}: {
  state: string;
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <div className={`app-panel ${className}`}>
      <AsciiField />
      <div className="app-bar">
        <div className="app-id">
          <img src={`${import.meta.env.BASE_URL}logo.png`} alt="" className="app-logo" />
          <span className="app-name">jen</span>
          <span className="app-slash">/</span>
          <span className="app-state">{state}</span>
        </div>
        <div className="app-bar-end">
          <span className="app-settings">settings</span>
          <span className="app-controls" aria-hidden="true">
            <i className="app-min" />
            <i className="app-max" />
            <i className="app-close" />
          </span>
        </div>
      </div>
      {children}
    </div>
  );
}

const GITHUB_URL = "https://github.com/SehajveerSingh2005/jen";
const RELEASES_URL = "https://github.com/SehajveerSingh2005/jen/releases/latest";

// Define the scroll sections, their associated chat bubble, and orb state
const SECTIONS = [
  { 
    id: 'hero', 
    bubble: null,
    state: 'thinking' as AgentState, 
    colors: ["#ffffff", "#67e8f9"] as [string, string] 
  },
  { 
    id: 'wake', 
    bubble: null,
    state: 'listening' as AgentState, 
    colors: ["#e0f7ff", "#38bdf8"] as [string, string]
  },
  { 
    id: 'music', 
    bubble: "play some Drake", 
    state: 'listening' as AgentState, 
    colors: ["#e0f7ff", "#38bdf8"] as [string, string]
  },
  { 
    id: 'search', 
    bubble: "search google for latest space news", 
    state: 'thinking' as AgentState, 
    colors: ["#f5f3ff", "#c4b5fd"] as [string, string]
  },
  { 
    id: 'apps', 
    bubble: "open notepad", 
    state: 'talking' as AgentState, 
    colors: ["#ecfdf5", "#34d399"] as [string, string]
  },
  {
    id: 'performance',
    bubble: null,
    state: 'thinking' as AgentState,
    colors: ["#f8fbff", "#7dd3fc"] as [string, string]
  },
  {
    id: 'roadmap',
    bubble: null,
    state: 'thinking' as AgentState,
    colors: ["#f8fbff", "#7dd3fc"] as [string, string]
  },
  {
    id: 'download',
    bubble: null,
    state: 'thinking' as AgentState,
    colors: ["#f8fbff", "#7dd3fc"] as [string, string]
  }
];

function Website() {
  const [activeIdx, setActiveIdx] = useState(0);
  const [windowHeight, setWindowHeight] = useState(1000);
  const [windowWidth, setWindowWidth] = useState(1440);
  const audioRef = useRef<HTMLAudioElement>(null);
  const [isPlaying, setIsPlaying] = useState(false);
  const [downloadUrl, setDownloadUrl] = useState(RELEASES_URL);
  const [version, setVersion] = useState("v0.1.0");
  const [isAudioUnlocked, setIsAudioUnlocked] = useState(false);
  const [view, setView] = useState<'home' | 'changelog'>('home');
  const [theme, setTheme] = useState<'light' | 'dark'>(() => {
    if (typeof window !== 'undefined') {
      const saved = localStorage.getItem('theme');
      if (saved === 'light' || saved === 'dark') return saved;
      return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
    }
    return 'light';
  });

  useEffect(() => {
    const root = window.document.documentElement;
    if (theme === 'dark') {
      root.classList.add('dark');
    } else {
      root.classList.remove('dark');
    }
    localStorage.setItem('theme', theme);
  }, [theme]);

  useEffect(() => {
    window.scrollTo({ top: 0, behavior: 'smooth' });
  }, [view]);

  useEffect(() => {
    if (view !== 'home' && audioRef.current) {
      audioRef.current.pause();
      setIsPlaying(false);
    }
  }, [view]);

  useEffect(() => {
    fetch("https://api.github.com/repos/SehajveerSingh2005/jen/releases/latest")
      .then(res => res.json())
      .then(data => {
        if (data && data.tag_name) {
          setVersion(data.tag_name);
        }
        if (data && data.assets) {
          // Look for an MSI or EXE installer
          const installerAsset = data.assets.find((a: any) => a.name.endsWith('.msi') || a.name.endsWith('-setup.exe'));
          if (installerAsset) {
            setDownloadUrl(installerAsset.browser_download_url);
          }
        }
      })
      .catch(err => console.error("Failed to fetch latest release:", err));
  }, []);

  useEffect(() => {
    if (activeIdx === 2) {
      if (audioRef.current) {
        audioRef.current.play().then(() => {
          setIsPlaying(true);
          setIsAudioUnlocked(true);
        }).catch(e => {
          console.log("Auto-play prevented by browser policy", e);
          setIsPlaying(false);
        });
      }
    } else {
      if (audioRef.current) {
        audioRef.current.pause();
        setIsPlaying(false);
      }
    }
  }, [activeIdx, isAudioUnlocked]);

  // Global click listener to unlock audio APIs on first interaction
  useEffect(() => {
    if (isAudioUnlocked) return;
    const handleGlobalInteraction = () => {
      setIsAudioUnlocked(true);
    };
    window.addEventListener('click', handleGlobalInteraction, { once: true });
    window.addEventListener('touchstart', handleGlobalInteraction, { once: true });
    return () => {
      window.removeEventListener('click', handleGlobalInteraction);
      window.removeEventListener('touchstart', handleGlobalInteraction);
    };
  }, [isAudioUnlocked]);
  
  useEffect(() => {
    const syncViewport = () => {
      setWindowHeight(window.innerHeight);
      setWindowWidth(window.innerWidth);
    };
    syncViewport();
    window.addEventListener("resize", syncViewport);
    return () => window.removeEventListener("resize", syncViewport);
  }, []);

  const { scrollY } = useScroll();
  
  const scrollDistance = windowHeight * 0.5;
  
  // When width/height is 380, center is at 380/2 = 190.
  // Container bottom is at 32px. Center from bottom = 190 + 32 = 222px.
  // We want the orb center to be 45vh from the bottom in the Hero section.
  const targetCenter = 0.45 * windowHeight;
  const startY = -(targetCenter - 275);

  // Animate width and height directly for perfect DOM layout. The dark
  // Liquid Ink face needs a little more air than the old transparent shader on
  // shorter windows, so the hero size follows the viewport height.
  const heroOrbSize = Math.min(250, Math.max(200, windowHeight * 0.28));
  const scrolledOrbSize = windowWidth < 760 ? 84 : 108;
  const orbSize = useTransform(scrollY, [0, scrollDistance], [heroOrbSize, scrolledOrbSize]);
  const orbY = useTransform(scrollY, [0, scrollDistance], [startY, 0]);
  const bubbleBottom = useTransform(orbSize, (size) => 32 + Number(size) + 24);

  return (
    <div className="min-h-screen relative overflow-x-hidden bg-[var(--bg-color)] font-sans selection:bg-black selection:text-white dark:selection:bg-white dark:selection:text-black transition-colors duration-350">
      <div className="grain-overlay" />
      
      {/* Navigation */}
      <nav className="glass-nav">
        <div 
          onClick={() => setView('home')} 
          className="flex items-center gap-3 cursor-pointer group"
        >
          <img 
            src={`${import.meta.env.BASE_URL}logo.png`} 
            alt="Jen Logo" 
            className="w-8 h-8 drop-shadow-md group-hover:scale-105 transition-transform" 
          />
          <span className="font-medium tracking-tight text-black dark:text-white text-xl">Jen</span>
        </div>
        <div className="flex items-center gap-3 sm:gap-6 text-sm font-medium text-black/60 dark:text-white/60">
          <button 
            onClick={() => setView(view === 'home' ? 'changelog' : 'home')}
            className={`flex hover:text-black dark:hover:text-white transition-colors cursor-pointer text-sm border-none bg-transparent items-center h-8 ${
              view === 'changelog' 
                ? 'text-black dark:text-white font-semibold' 
                : 'text-black/60 dark:text-white/60'
            }`}
          >
            Changelog
          </button>
          <a 
            href={GITHUB_URL} 
            target="_blank"
            rel="noopener noreferrer"
            className="hidden sm:flex items-center h-8 hover:text-black dark:hover:text-white transition-colors"
          >
            GitHub
          </a>
          
          <div className="hidden sm:block w-px h-4 bg-black/10 dark:bg-white/15" />

          {/* Theme Switcher */}
          <button
            onClick={() => setTheme(theme === 'light' ? 'dark' : 'light')}
            className="w-8 h-8 rounded-full hover:bg-black/5 dark:hover:bg-white/5 transition-colors cursor-pointer text-black/65 dark:text-white/65 hover:text-black dark:hover:text-white border-none bg-transparent flex items-center justify-center"
            aria-label="Toggle Theme"
          >
            {theme === 'light' ? (
              <Moon className="w-4 h-4" />
            ) : (
              <Sun className="w-4 h-4" />
            )}
          </button>

          <a href={downloadUrl} className="btn-primary h-9 px-5 text-[13px] shadow-sm flex items-center justify-center">
            Download
          </a>
        </div>
      </nav>

      {/* The orb floats above every section and stays centred. */}
      {view === 'home' && (
        <div className="fixed bottom-[32px] left-0 right-0 z-50 flex justify-center pointer-events-none">
          <motion.div
            className="relative z-0 pointer-events-auto cursor-pointer"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            transition={{ duration: 0.5, delay: 0.5, ease: "easeOut" }}
            style={{ width: orbSize, height: orbSize, y: orbY }}
          >
            <Suspense fallback={<div className="w-full h-full rounded-full bg-black/[0.03] animate-pulse" />}>
              <Orb
                className="w-full h-full"
                colors={SECTIONS[activeIdx].colors}
                agentState={SECTIONS[activeIdx].state}
                resizeDebounce={0}
              />
            </Suspense>
          </motion.div>
        </div>
      )}

      {/* Chat bubble stays above content, positioned above the orb. */}
      {view === 'home' && (
        <motion.div
          className="fixed left-0 right-0 z-50 flex justify-center pointer-events-none"
          style={{ bottom: bubbleBottom }}
        >
          <div className="h-[60px] flex items-end justify-center">
            <AnimatePresence mode="wait">
              {SECTIONS[activeIdx].bubble && (
                <motion.div
                  key={SECTIONS[activeIdx].bubble}
                  initial={{ opacity: 0, y: 15, scale: 0.9 }}
                  animate={{ opacity: 1, y: 0, scale: 1 }}
                  exit={{ opacity: 0, y: -15, scale: 0.9 }}
                  transition={{ duration: 0.4, type: "spring", bounce: 0.4 }}
                  className="max-w-[calc(100vw-2rem)] px-6 py-3 bg-white/70 dark:bg-[#1A1A1E]/75 backdrop-blur-2xl border border-white/50 dark:border-white/10 shadow-[0_8px_32px_rgba(0,0,0,0.08)] dark:shadow-[0_8px_32px_rgba(0,0,0,0.4)] rounded-full text-center text-[15px] font-medium text-black dark:text-white pointer-events-auto sm:whitespace-nowrap"
                >
                  "{SECTIONS[activeIdx].bubble}"
                </motion.div>
              )}
            </AnimatePresence>
          </div>
        </motion.div>
      )}

      <main className="relative w-full pb-[20vh]">
        {view === 'home' ? (
          <>
            {/* 1. Hero Section */}
            <motion.section 
              className="min-h-screen flex flex-col items-center justify-start pt-[12vh] relative z-10"
          onViewportEnter={() => setActiveIdx(0)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <motion.div
            initial="hidden"
            animate="visible"
            className="text-center"
          >
            <motion.div 
              variants={{
                hidden: { opacity: 0, y: 15 },
                visible: { opacity: 1, y: 0 }
              }}
              transition={{ duration: 0.6, delay: 0.2 }}
              className="inline-flex items-center gap-2 px-3 py-1.5 rounded-full bg-black/5 dark:bg-white/5 border border-black/5 dark:border-white/5 mb-8"
            >
               <div className="w-2 h-2 rounded-full bg-[#27C93F] animate-pulse" />
               <span className="text-[11px] font-bold tracking-widest uppercase text-black/60 dark:text-white/60">{version} — Public Beta</span>
            </motion.div>
            
            <motion.h1 
              variants={{
                hidden: { opacity: 0, y: 25 },
                visible: { opacity: 1, y: 0 }
              }}
              transition={{ duration: 0.8, delay: 0.4, ease: [0.16, 1, 0.3, 1] }}
              className="text-[5.5rem] md:text-[7.5rem] font-medium tracking-tight leading-[0.9] text-black dark:text-white mb-4"
            >
              Meet Jen.
            </motion.h1>
            
            <motion.p 
              variants={{
                hidden: { opacity: 0, y: 20 },
                visible: { opacity: 1, y: 0 }
              }}
              transition={{ duration: 0.8, delay: 0.6, ease: [0.16, 1, 0.3, 1] }}
              className="text-xl md:text-3xl text-[var(--text-muted)] font-light tracking-tight max-w-sm md:max-w-none mx-auto"
            >
              Voice control that feels <span className="text-black dark:text-white italic pr-1">native</span>.
            </motion.p>

            <motion.div
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.8, delay: 0.75, ease: [0.16, 1, 0.3, 1] }}
              className="hero-command"
            >
              <span className="hero-command-glyph" aria-hidden="true" />
              <span>ask, open, play…</span>
              <span className="hero-command-caret" aria-hidden="true" />
            </motion.div>
          </motion.div>
          
          <motion.div 
            className="absolute bottom-12 opacity-30 flex flex-col items-center gap-2"
            initial={{ opacity: 0 }}
            animate={{ opacity: 0.3 }}
            transition={{ delay: 1, duration: 1 }}
          >
            <span className="text-[10px] uppercase tracking-[0.2em] font-bold text-black dark:text-white">Scroll</span>
            <div className="w-[1px] h-12 bg-black dark:bg-white bg-gradient-to-b from-black dark:from-white to-transparent" />
          </motion.div>
        </motion.section>

        {/* 1.5. Wake Word & Keybind */}
        <motion.section
          id="wake"
          className="section-shell px-6"
          onViewportEnter={() => setActiveIdx(1)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <div className="wake-grid max-w-6xl mx-auto">
            <motion.div
              className="wake-story"
              initial={{ opacity: 0, y: 18 }}
              whileInView={{ opacity: 1, y: 0 }}
              viewport={{ margin: "-20% 0px -20% 0px" }}
              transition={{ duration: 0.65 }}
            >
              <p className="section-rail">jen / wake</p>
              <h2 className="section-title text-left">Say hey.</h2>
              <p className="section-sub text-left mx-0">
                Jen listens for one phrase, locally, and opens the composer when you say it. Prefer keys? The shortcut reaches it from any app.
              </p>
              <div className="mt-7 flex flex-wrap gap-2">
                <span className="section-chip"><i /> Wake word on</span>
                <span className="section-chip">Ctrl + Shift + R</span>
              </div>
            </motion.div>

            <motion.div
              className="wake-panel"
              initial={{ opacity: 0, y: 22, scale: 0.985 }}
              whileInView={{ opacity: 1, y: 0, scale: 1 }}
              viewport={{ margin: "-15% 0px -15% 0px" }}
              transition={{ duration: 0.75, delay: 0.08 }}
            >
              <AppPanel state="ready" className="app-panel-wake">
                <div className="app-idle">
                  <p className="app-hey">hey.</p>
                  <p className="app-sub">I&apos;m Jen. Ask, open, play, or say &ldquo;Hey Jen&rdquo;.</p>
                  <div className="app-suggestions">
                    <span className="app-suggestion">Open Notepad</span>
                    <span className="app-suggestion">Weather in Tokyo</span>
                  </div>
                  <div className="app-composer app-composer-idle">
                    <span className="app-talk"><span className="app-talk-glyph" aria-hidden="true" /> talk</span>
                    <span className="app-placeholder">ask, open, play…</span>
                    <span className="app-send" aria-hidden="true">→</span>
                  </div>
                  <div className="app-dock">
                    <span>Wake word <b>On</b></span>
                    <span>Spoken replies <b>On</b></span>
                    <span>Speech <b>Local</b></span>
                  </div>
                </div>
              </AppPanel>
            </motion.div>
          </div>
        </motion.section>

        {/* 2. Showcase: Music (Apple Music macOS UI) */}
        <motion.section 
          className="min-h-screen flex items-center justify-center relative z-10"
          onViewportEnter={() => setActiveIdx(2)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <audio 
            ref={audioRef} 
            src={`${import.meta.env.BASE_URL}gods-plan.mp3`} 
            loop 
            preload="auto"
            onLoadedMetadata={(e) => { e.currentTarget.currentTime = 87; }}
          />
          
          <motion.div 
            className="w-[800px] h-[500px] rounded-2xl bg-[#F5F5F7]/80 dark:bg-[#1A1A1E]/80 backdrop-blur-3xl shadow-[0_20px_40px_rgba(0,0,0,0.15)] dark:shadow-[0_20px_40px_rgba(0,0,0,0.5)] border border-white/60 dark:border-white/5 flex overflow-hidden relative"
            initial={{ opacity: 0, scale: 0.95, y: 40 }}
            whileInView={{ opacity: 1, scale: 1, y: 0 }}
            viewport={{ margin: "-20% 0px -20% 0px" }}
            transition={{ type: "spring", stiffness: 100, damping: 20 }}
          >
            {/* Sidebar */}
            <div className="w-[240px] bg-black/[0.03] dark:bg-white/[0.02] border-r border-black/5 dark:border-white/5 flex flex-col relative z-20">
              {/* macOS Traffic Lights */}
              <div className="h-[52px] flex items-center px-4 gap-2">
                <div className="w-3 h-3 rounded-full bg-[#FF5F56] border border-[#E0443E]" />
                <div className="w-3 h-3 rounded-full bg-[#FFBD2E] border border-[#DEA123]" />
                <div className="w-3 h-3 rounded-full bg-[#27C93F] border border-[#1AAB29]" />
              </div>

              {/* Sidebar Content */}
              <div className="px-3 py-2 space-y-1">
                <p className="text-xs font-semibold text-[var(--text-muted)] mb-2 px-2 mt-2">Apple Music</p>
                <div className="flex items-center gap-3 px-2 py-1.5 rounded-md bg-black/5 dark:bg-white/5 text-[#FA243C]">
                  <Play className="w-4 h-4 fill-current" />
                  <span className="text-[13px] font-medium">Listen Now</span>
                </div>
                <div className="flex items-center gap-3 px-2 py-1.5 rounded-md hover:bg-black/5 dark:hover:bg-white/5 text-[var(--text-muted)] transition-colors cursor-pointer">
                  <Compass className="w-4 h-4" />
                  <span className="text-[13px] font-medium">Browse</span>
                </div>
                <div className="flex items-center gap-3 px-2 py-1.5 rounded-md hover:bg-black/5 dark:hover:bg-white/5 text-[var(--text-muted)] transition-colors cursor-pointer">
                  <Radio className="w-4 h-4" />
                  <span className="text-[13px] font-medium">Radio</span>
                </div>
              </div>
            </div>

            {/* Main Content Area */}
            <div className="flex-1 flex flex-col relative z-10 bg-white/20 dark:bg-black/20">
              {/* Top Control Bar */}
              <div className="h-[52px] flex items-center justify-between px-6 border-b border-black/5 dark:border-white/5 bg-white/40 dark:bg-black/40 backdrop-blur-md absolute top-0 left-0 right-0 z-20">
                {/* Transport Controls */}
                <div className="flex items-center gap-6">
                  <SkipBack className="w-4 h-4 text-[var(--text-muted)] hover:text-black dark:hover:text-white cursor-pointer transition-colors" />
                  <button 
                    onClick={(e) => {
                      e.stopPropagation();
                      if (isPlaying) { 
                        audioRef.current?.pause(); 
                        setIsPlaying(false); 
                      } else { 
                        audioRef.current?.play().then(() => {
                          setIsPlaying(true);
                          setIsAudioUnlocked(true);
                        }); 
                      }
                    }}
                    className="w-8 h-8 rounded-full bg-black/[0.05] dark:bg-white/[0.05] flex items-center justify-center hover:bg-black/10 dark:hover:bg-white/10 transition-colors"
                  >
                    {isPlaying ? <Pause className="w-4 h-4 text-black dark:text-white fill-black dark:fill-white" /> : <Play className="w-4 h-4 text-black dark:text-white fill-black dark:fill-white ml-0.5" />}
                  </button>
                  <SkipForward className="w-4 h-4 text-[var(--text-muted)] hover:text-black dark:hover:text-white cursor-pointer transition-colors" />
                </div>

                {/* Scrubber / LCD display */}
                <div className="w-[240px] h-8 rounded-md bg-black/[0.03] dark:bg-white/[0.03] border border-black/5 dark:border-white/5 flex items-center justify-center relative overflow-hidden">
                   {isPlaying && (
                     <motion.div 
                       className="absolute left-0 top-0 bottom-0 bg-black/5 dark:bg-white/5"
                       initial={{ width: "0%" }}
                       animate={{ width: "100%" }}
                       transition={{ duration: 240, ease: "linear" }}
                     />
                   )}
                   <span className="text-[11px] font-medium text-black dark:text-white z-10 relative">Drake — God's Plan</span>
                </div>

                {/* Volume & Extras */}
                <div className="flex items-center gap-4">
                  <Mic2 className="w-4 h-4 text-[var(--text-muted)]" />
                  <ListMusic className="w-4 h-4 text-[var(--text-muted)]" />
                  <div className="flex items-center gap-2">
                    <Volume2 className="w-4 h-4 text-[var(--text-muted)]" />
                    <div className="w-16 h-1.5 rounded-full bg-black/10 dark:bg-white/10">
                      <div className="w-2/3 h-full rounded-full bg-[var(--text-muted)]" />
                    </div>
                  </div>
                </div>
              </div>

              {/* Now Playing Visuals */}
              <div className="flex-1 pt-[52px] flex items-center justify-center p-12">
                 <div className="flex gap-12 items-center w-full max-w-2xl pl-8">
                    {/* Album Art */}
                    <div className="w-[240px] h-[240px] rounded-lg shadow-[0_20px_40px_rgba(0,0,0,0.2)] relative overflow-hidden shrink-0 group">
                      <img src={`${import.meta.env.BASE_URL}gods-plan.jpg`} alt="God's Plan" className="w-full h-full object-cover" />
                      <div className="absolute inset-0 bg-black/20 opacity-0 group-hover:opacity-100 transition-opacity" />
                    </div>

                    {/* Song Info */}
                    <div className="flex flex-col">
                      <h2 className="text-3xl font-bold text-black dark:text-white tracking-tight mb-2">God's Plan</h2>
                      <p className="text-lg text-[#FA243C] font-medium mb-4">Drake</p>
                      <p className="text-[13px] text-[var(--text-muted)] font-medium">Scorpion • 2018</p>
                    </div>
                 </div>
              </div>
            </div>
          </motion.div>
        </motion.section>

        {/* 3. Showcase: Smart Search */}
        <motion.section 
          className="min-h-screen flex items-center justify-center relative z-10"
          onViewportEnter={() => setActiveIdx(3)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <motion.div 
            className="w-[680px] rounded-2xl bg-[#F5F5F7]/90 dark:bg-[#1A1A1E]/90 backdrop-blur-3xl shadow-[0_30px_60px_rgba(0,0,0,0.15)] dark:shadow-[0_30px_60px_rgba(0,0,0,0.5)] border border-white/60 dark:border-white/5 overflow-hidden flex flex-col"
            initial={{ opacity: 0, scale: 0.95, y: -20 }}
            whileInView={{ opacity: 1, scale: 1, y: 0 }}
            viewport={{ margin: "-20% 0px -20% 0px" }}
            transition={{ type: "spring", stiffness: 300, damping: 30 }}
          >
            {/* Search Input Area */}
            <div className="flex items-center gap-4 px-6 py-5 border-b border-black/5 dark:border-white/5 bg-white/30 dark:bg-black/30">
              <Search className="w-8 h-8 text-[var(--text-muted)]" />
              <div className="flex-1 text-3xl font-light text-black dark:text-white outline-none bg-transparent">
                 latest space news
              </div>
              <img src={`${import.meta.env.BASE_URL}logo.png`} alt="Jen" className="w-8 h-8 opacity-20 grayscale dark:invert" />
            </div>

            {/* Results Area */}
            <div className="flex h-[380px]">
               {/* Left Sidebar (Categories) */}
               <div className="w-[180px] border-r border-black/5 dark:border-white/5 p-2 flex flex-col gap-1 bg-white/20 dark:bg-black/20">
                  <div className="px-3 py-1.5 rounded-lg bg-[#0062E3] text-white font-medium text-[13px] flex items-center justify-between shadow-sm">
                     Top Hits
                  </div>
                  <div className="px-3 py-1.5 rounded-lg text-black/70 dark:text-white/70 font-medium text-[13px]">
                     Siri Knowledge
                  </div>
                  <div className="px-3 py-1.5 rounded-lg text-black/70 dark:text-white/70 font-medium text-[13px]">
                     News
                  </div>
                  <div className="px-3 py-1.5 rounded-lg text-black/70 dark:text-white/70 font-medium text-[13px]">
                     Web Search
                  </div>
               </div>

               {/* Right Content (Rich Result) */}
               <div className="flex-1 p-6 bg-white/10 dark:bg-black/10 flex flex-col">
                  <div className="flex gap-6 items-start">
                     {/* Thumbnail */}
                     <div className="w-[120px] h-[120px] rounded-xl bg-[url('https://images.unsplash.com/photo-1614730321146-b6fa6a46bcb4?q=80&w=2574&auto=format&fit=crop')] bg-cover bg-center shadow-md flex-shrink-0" />
                     {/* Info */}
                     <div className="flex flex-col">
                        <h3 className="text-2xl font-bold text-black dark:text-white mb-1">James Webb Space Telescope</h3>
                        <p className="text-sm font-medium text-[var(--text-muted)] mb-3">Siri Knowledge</p>
                        <p className="text-[13px] text-black/70 dark:text-white/70 leading-relaxed">
                          The James Webb Space Telescope is a space telescope designed primarily to conduct infrared astronomy. As the largest telescope in space, it is equipped with high-resolution and highly sensitive instruments, allowing it to view objects too old, distant, or faint for the Hubble Space Telescope.
                        </p>
                        <div className="mt-4 flex gap-2">
                           <div className="px-3 py-1 rounded-full bg-blue-500/10 text-blue-600 text-[11px] font-bold uppercase tracking-wide">NASA.gov</div>
                           <div className="px-3 py-1 rounded-full bg-black/5 dark:bg-white/5 text-black/60 dark:text-white/65 text-[11px] font-bold uppercase tracking-wide">Wikipedia</div>
                        </div>
                     </div>
                  </div>
               </div>
            </div>
          </motion.div>
        </motion.section>

        {/* 4. Showcase: App Control */}
        <motion.section
          className="min-h-screen flex items-center justify-center relative z-10 px-4"
          onViewportEnter={() => setActiveIdx(4)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <motion.div
            className="w-full max-w-[1000px]"
            initial={{ opacity: 0, scale: 0.97, y: 30 }}
            whileInView={{ opacity: 1, scale: 1, y: 0 }}
            viewport={{ margin: "-20% 0px -20% 0px" }}
            transition={{ type: "spring", stiffness: 120, damping: 22 }}
          >
            <WindowsMock />
          </motion.div>
        </motion.section>

        {/* 5. Performance Section */}
        <motion.section
          id="performance"
          className="section-shell px-6"
          onViewportEnter={() => setActiveIdx(5)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <div className="max-w-5xl mx-auto">
            <motion.div
              className="text-center"
              initial={{ opacity: 0, y: 16 }}
              whileInView={{ opacity: 1, y: 0 }}
              viewport={{ margin: "-20% 0px -20% 0px" }}
              transition={{ duration: 0.6 }}
            >
              <p className="section-rail">jen / fast path</p>
              <h2 className="section-title">Fast, quietly.</h2>
              <p className="section-sub">
                The shell stays out of the way. Everyday commands resolve before a model is involved, and the local model is ready when you need it.
              </p>
            </motion.div>

            <motion.div
              className="app-console mt-12"
              initial={{ opacity: 0, y: 22 }}
              whileInView={{ opacity: 1, y: 0 }}
              viewport={{ margin: "-15% 0px -15% 0px" }}
              transition={{ duration: 0.7, delay: 0.05 }}
            >
              <AsciiField />
              <div className="app-console-head">
                <span className="app-rail">jen / fast path</span>
                <span className="app-live"><i /> local</span>
              </div>

              <div className="app-telemetry">
                <span><b>0</b> model calls</span>
                <span><b>23 MB</b> native shell</span>
                <span><b>120 s</b> idle release</span>
                <span><b>Vulkan</b> GPU first · CPU fallback</span>
              </div>

              <div className="app-command">
                <span className="app-sender">you</span>
                <p>open notepad</p>
                <span className="app-done"><Check className="w-3.5 h-3.5" /> done</span>
              </div>

              <div className="app-route" aria-hidden="true">
                <span>request</span>
                <i className="app-route-line"><b /></i>
                <span>intent</span>
                <i className="app-route-line app-route-line-alt"><b /></i>
                <span>execute</span>
              </div>
            </motion.div>
          </div>
        </motion.section>

        {/* 6. Roadmap Section */}
        <motion.section
          id="roadmap"
          className="section-shell px-6 bg-[#f7f7f9] dark:bg-[#0b0b0d]"
          onViewportEnter={() => setActiveIdx(6)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <div className="max-w-6xl mx-auto">
            <motion.div
              className="text-center"
              initial={{ opacity: 0, y: 16 }}
              whileInView={{ opacity: 1, y: 0 }}
              viewport={{ margin: "-20% 0px -20% 0px" }}
              transition={{ duration: 0.6 }}
            >
              <p className="section-rail">jen / next</p>
              <h2 className="section-title">The next conversations.</h2>
              <p className="section-sub">
                A few directions we are building toward — less setup, more flow.
              </p>
            </motion.div>

            <motion.div
              className="mt-12"
              initial={{ opacity: 0, y: 22 }}
              whileInView={{ opacity: 1, y: 0 }}
              viewport={{ margin: "-15% 0px -15% 0px" }}
              transition={{ duration: 0.7, delay: 0.05 }}
            >
              <AppPanel state="next" className="app-panel-chat">
                <div className="app-chat-grid">
                  <div className="app-thread">
                    <div className="app-thread-inner">
                    <div className="app-message app-message-user">
                      <p>remind me to call mom at six</p>
                    </div>
                    <div className="app-message app-message-jen">
                      <span>jen</span>
                      <p>noted. want it every Tuesday?</p>
                    </div>
                    <div className="app-message app-message-user">
                      <p>yes, and play something quiet</p>
                    </div>
                    <div className="app-message app-message-jen">
                      <span>jen</span>
                      <p>done. starting your evening playlist.</p>
                    </div>
                    <div className="app-composer app-composer-chat">
                      <span className="app-talk"><span className="app-talk-glyph" aria-hidden="true" /> talk</span>
                      <span className="app-placeholder">ask, open, play…</span>
                      <span className="app-send" aria-hidden="true">→</span>
                    </div>
                    </div>
                  </div>

                  <aside className="app-horizon">
                    <div className="app-horizon-head">
                      <p className="app-rail">on the horizon</p>
                      <span className="app-explore">in exploration</span>
                    </div>
                    {[
                      ["Memory that keeps up", "Follow-ups without repeating yourself."],
                      ["Conversation that flows", "Interrupt, correct, keep talking."],
                      ["Every app, one voice", "Music, notes, files, and more."],
                      ["Private by default", "Local first; cloud only when asked."],
                    ].map(([title, body], index) => (
                      <div className="app-horizon-item" key={title}>
                        <span className="app-horizon-index">{String(index + 1).padStart(2, "0")}</span>
                        <div>
                          <p>{title}</p>
                          <span>{body}</span>
                        </div>
                      </div>
                    ))}
                  </aside>
                </div>
              </AppPanel>
            </motion.div>
          </div>
        </motion.section>

        {/* 7. Download footer */}
        <motion.section
          id="download"
          className="section-shell px-6"
          onViewportEnter={() => setActiveIdx(7)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <motion.div
            className="app-closing"
            initial={{ opacity: 0, y: 20 }}
            whileInView={{ opacity: 1, y: 0 }}
            viewport={{ margin: "-20% 0px -20% 0px" }}
            transition={{ duration: 0.7 }}
          >
            <AsciiField />
            <p className="app-rail">jen / ready</p>
            <h2 className="section-title app-closing-title">Take Jen home.</h2>
            <p className="section-sub app-closing-sub">
              Install the shell once. Models and speech components arrive the first time they are needed.
            </p>
            <div className="app-closing-actions">
              <a href={downloadUrl} className="app-download-primary">
                <Monitor className="w-4 h-4" />
                Download for Windows
              </a>
              <a href={GITHUB_URL} className="app-download-ghost">
                <Github className="w-4 h-4" />
                View source
              </a>
            </div>
            <p className="app-closing-meta">Windows 10/11 · 64-bit · local by default</p>
          </motion.div>
        </motion.section>
          </>
        ) : (
          <ChangelogView onBack={() => setView('home')} />
        )}
      </main>
    </div>
  );
}

function WindowsMock() {
  return (
    <div className="windows-scene" role="img" aria-label="Jen typing a list in Notepad on a Windows desktop">
      <div className="windows-wallpaper" />
      <span className="windows-label">JEN · WINDOWS</span>

      <div className="windows-notepad">
        <div className="windows-titlebar">
          <span className="windows-title"><FileText /> Untitled - Notepad</span>
          <span className="windows-controls" aria-hidden="true">
            <i className="minimize" />
            <i className="maximize" />
            <i className="close" />
          </span>
        </div>
        <div className="windows-notepad-body">
          <p>tomorrow</p>
          <p>— send the invoice</p>
          <p>— book the 9:30 call</p>
          <p>— pick up the package</p>
          <span className="windows-caret" />
        </div>
      </div>

      <div className="windows-jen">
        <div className="windows-jen-orb">
          <Orb agentState="talking" colors={["#ecfdf5", "#34d399"]} />
        </div>
        <div className="windows-jen-copy">
          <span>hey jen</span>
          <strong>type tomorrow's list in notepad</strong>
        </div>
        <span className="windows-done"><Check /> done</span>
      </div>

      <div className="windows-toast"><Check /> Notepad is ready</div>

      <div className="windows-taskbar">
        <span className="windows-start" aria-hidden="true">
          <i /><i /><i /><i />
        </span>
        <span className="windows-search"><Search /> <span>Search</span></span>
        <span className="windows-apps" aria-hidden="true"><FileText /><Folder /><Globe2 /></span>
        <span className="windows-clock"><strong>9:41 AM</strong><small>12/07/2026</small></span>
      </div>
    </div>
  )
}

interface ChangelogItem {
  version: string;
  date: string;
  tagline: string;
  isLatest?: boolean;
  categories: {
    title: "Features" | "Improvements" | "Bug Fixes";
    items: string[];
  }[];
}

const CHANGELOG_DATA: ChangelogItem[] = [
  {
    version: "v0.3.1b",
    date: "May 19, 2026",
    tagline: "Auto-Update Engine & Suffix Normalization",
    isLatest: true,
    categories: [
      {
        title: "Features",
        items: [
          "Auto-Update Engine: Integrated a check for updates directly into Settings, allowing you to configure updates easily.",
          "Version Manifest Check: Clients now retrieve and parse official version health details dynamically."
        ]
      },
      {
        title: "Bug Fixes",
        items: [
          "MSI Tag Compatibility: Normalized build tags by resolving a suffix naming issue to ensure Windows MSI installers compile correctly."
        ]
      }
    ]
  },
  {
    version: "v0.3",
    date: "May 19, 2026",
    tagline: "Voice Control Suite & Sensitive Command Shield",
    categories: [
      {
        title: "Features",
        items: [
          "System Control Commands: Manage screenshots, trigger clipboard actions, and launch system apps like Calculator or Paint via voice.",
          "Power Controls: Shut down, restart, hibernate, lock, or put your computer to sleep hands-free.",
          "Sensitive Command Protection: Toggle guard options in Settings to block power commands from voice activation, flashing the orb red when blocked.",
          "Screen Brightness: Added native control dependencies to easily adjust screen intensity by voice."
        ]
      },
      {
        title: "Improvements",
        items: [
          "Process Cleanup Failsafe: Reconfigured sidecar handlers to prevent orphaned background stt.exe processes after window closure.",
          "Seamless Audio Switcher: Enabled automatic audio source handovers without triggering blocker dialogue boxes."
        ]
      }
    ]
  },
  {
    version: "v0.2.11 beta",
    date: "May 10, 2026",
    tagline: "Always-Listening Wake Word & Theme Overhaul",
    categories: [
      {
        title: "Features",
        items: [
          "Voice Activation Word: Introduced support for the custom hands-free wake word ('Hey Jen') for completely offline activation.",
          "Global SUMMON Hotkey: Configure Ctrl + Shift + R to open or hide the companion window instantly from any active application."
        ]
      },
      {
        title: "Bug Fixes",
        items: [
          "OpenWakeWord Sidecar Pathing: Resolved packaging issues where critical assets and wake word templates were missing from the production directory.",
          "Type & CSS Polish: Cleaned up TS mismatches and UI style rules for a smooth launch configuration."
        ]
      }
    ]
  }
];

function ChangelogView({ onBack }: { onBack: () => void }) {
  return (
    <motion.div 
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.6, ease: [0.22, 1, 0.36, 1] }}
      className="max-w-4xl mx-auto px-6 pt-32 pb-48"
    >
      {/* Back Button */}
      <button
        onClick={onBack}
        className="inline-flex items-center gap-2 text-xs font-mono uppercase tracking-widest text-black/40 dark:text-white/40 hover:text-black dark:hover:text-white transition-colors mb-10 cursor-pointer border-none bg-transparent group"
      >
        <ArrowLeft className="w-3.5 h-3.5 group-hover:-translate-x-1 transition-transform" />
        Back to Home
      </button>

      {/* Header */}
      <div className="mb-12 text-left">
        <div className="inline-flex items-center gap-2 px-2.5 py-1 rounded-full bg-black/5 dark:bg-white/5 border border-black/5 dark:border-white/5 mb-6">
          <History className="w-3.5 h-3.5 text-black/60 dark:text-white/60" />
          <span className="text-[10px] font-mono uppercase tracking-widest text-black/60 dark:text-white/60">System Feed</span>
        </div>
        
        <h1 className="text-6xl md:text-7xl font-medium tracking-tight text-black dark:text-white mb-6 leading-none">
          Releases<span className="text-black/25 dark:text-white/25">.</span>
        </h1>
        
        <p className="text-lg md:text-xl text-black/50 dark:text-white/50 font-light max-w-xl leading-relaxed">
          Continuous iterations, minor details, and major upgrades. Track the engineering timeline of Jen.
        </p>
      </div>

      {/* Changelog Cards Stack */}
      <div className="space-y-12">
        {CHANGELOG_DATA.map((release) => (
          <div 
            key={release.version}
            className="bg-white dark:bg-white/[0.03] border border-black/[0.06] dark:border-white/10 rounded-[32px] p-8 md:p-12 shadow-[0_4px_30px_rgba(0,0,0,0.01)] dark:shadow-[0_4px_30px_rgba(0,0,0,0.3)] hover:border-black/10 dark:hover:border-white/20 transition-all duration-300 relative overflow-hidden group"
          >
            {/* Subtle Gradient Glow for Latest Release */}
            {release.isLatest && (
              <div className="absolute top-0 right-0 w-80 h-80 bg-indigo-500/5 blur-[80px] rounded-full pointer-events-none" />
            )}

            {/* Top Meta info */}
            <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 border-b border-black/5 dark:border-white/5 pb-6 mb-8">
              <div className="flex items-center gap-3">
                <span className={`font-mono text-base font-semibold tracking-tight px-3 py-1 rounded-lg ${
                  release.isLatest 
                    ? 'bg-black dark:bg-white text-white dark:text-black' 
                    : 'bg-black/5 dark:bg-white/5 text-black/60 dark:text-white/60'
                }`}>
                  {release.version}
                </span>
                {release.isLatest && (
                  <span className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-[10px] font-mono tracking-widest bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 border border-emerald-500/15 dark:border-emerald-500/30">
                    <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 animate-pulse" />
                    Latest
                  </span>
                )}
              </div>
              
              <span className="font-mono text-xs text-black/35 dark:text-white/35 tracking-wider">
                {release.date}
              </span>
            </div>

            {/* Tagline */}
            <h3 className="text-3xl md:text-4xl font-medium tracking-tight text-black dark:text-white mb-8 leading-tight">
              {release.tagline}
            </h3>

            {/* Custom Monospaced Categories list */}
            <div className="space-y-6">
              {release.categories.map((cat) => {
                const getCategoryHeader = () => {
                  switch (cat.title) {
                    case "Features":
                      return (
                        <div className="flex items-center gap-2 px-3 py-1 rounded-lg bg-indigo-50 dark:bg-indigo-950/30 border border-indigo-100/50 dark:border-indigo-900/30 w-fit">
                          <span className="w-1.5 h-1.5 rounded-full bg-indigo-500" />
                          <span className="font-mono text-[10px] font-bold tracking-wider text-indigo-600 dark:text-indigo-400 uppercase">Features</span>
                        </div>
                      );
                    case "Improvements":
                      return (
                        <div className="flex items-center gap-2 px-3 py-1 rounded-lg bg-emerald-50 dark:bg-emerald-950/30 border border-emerald-100/50 dark:border-emerald-900/30 w-fit">
                          <span className="w-1.5 h-1.5 rounded-full bg-emerald-500" />
                          <span className="font-mono text-[10px] font-bold tracking-wider text-emerald-600 dark:text-emerald-400 uppercase">Improvements</span>
                        </div>
                      );
                    case "Bug Fixes":
                      return (
                        <div className="flex items-center gap-2 px-3 py-1 rounded-lg bg-amber-50 dark:bg-amber-950/30 border border-amber-100/50 dark:border-amber-900/30 w-fit">
                          <span className="w-1.5 h-1.5 rounded-full bg-amber-500" />
                          <span className="font-mono text-[10px] font-bold tracking-wider text-amber-600 dark:text-amber-400 uppercase">Bug Fixes</span>
                        </div>
                      );
                  }
                };

                return (
                  <div key={cat.title} className="bg-black/[0.01] dark:bg-white/[0.01] border border-black/[0.04] dark:border-white/10 rounded-2xl p-6 md:p-8 space-y-6">
                    {/* Category Title Badge */}
                    {getCategoryHeader()}

                    {/* Content List */}
                    <div className="space-y-4">
                      {cat.items.map((item, itemIdx) => {
                        const parts = item.split(":");
                        if (parts.length > 1) {
                          return (
                            <div key={itemIdx} className="flex gap-3 items-start text-left text-[15px] leading-relaxed border-b border-black/[0.03] dark:border-white/[0.03] pb-4 last:border-0 last:pb-0">
                              <span className="text-black/30 dark:text-white/30 select-none mt-1 font-mono text-xs">—</span>
                              <div>
                                <span className="font-semibold text-black dark:text-white tracking-tight">{parts[0]}</span>
                                <span className="text-black/65 dark:text-white/65">: {parts.slice(1).join(":")}</span>
                              </div>
                            </div>
                          );
                        }
                        return (
                          <div key={itemIdx} className="flex gap-3 items-start text-left text-[15px] leading-relaxed text-black/65 dark:text-white/65 border-b border-black/[0.03] dark:border-white/[0.03] pb-4 last:border-0 last:pb-0">
                            <span className="text-black/30 dark:text-white/30 select-none mt-1 font-mono text-xs">—</span>
                            <span>{item}</span>
                          </div>
                        );
                      })}
                    </div>
                  </div>
                );
              })}
            </div>

          </div>
        ))}
      </div>
    </motion.div>
  );
}

const rootElement = document.getElementById("root");
if (rootElement) {
  ReactDOM.createRoot(rootElement).render(
    <React.StrictMode>
      <Website />
    </React.StrictMode>
  );
}
