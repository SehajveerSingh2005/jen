import React, { useState, useEffect, Suspense, useRef } from "react";
import ReactDOM from "react-dom/client";
import { motion, AnimatePresence, useReducedMotion, useScroll, useTransform } from "framer-motion";
import { Orb, AgentState } from "./components/Orb";
import { AsciiField } from "./components/AsciiField";
import { AmbientDots } from "./components/AmbientDots";
import GradientASCII from "./components/GradientASCII";
import { 
  Play, 
  Pause,
  SkipBack, 
  SkipForward, 
  Search,
  Monitor,
  Volume2,
  Mic2,
  ListMusic,
  Radio,
  Compass,
  ArrowLeft,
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

const NEXT_STEPS = [
  {
    prompt: "what about tomorrow?",
    title: "Memory that keeps up",
    body: "Jen keeps the thread, so follow-up questions still make sense.",
  },
  {
    prompt: "no, the other window",
    title: "Corrections that land",
    body: "Change your mind mid-sentence and keep going.",
  },
  {
    prompt: "tidy up before my call",
    title: "More of your apps",
    body: "Files, notes, reminders and music, all by voice.",
  },
  {
    prompt: "keep this on my PC",
    title: "Local by default",
    body: "More runs on your machine; the cloud waits for permission.",
  },
];

const GITHUB_URL = "https://github.com/SehajveerSingh2005/jen";
const RELEASES_URL = "https://github.com/SehajveerSingh2005/jen/releases/latest";

// Define the scroll sections, their associated chat bubble, and orb state
const SECTIONS = [
  {
    id: 'hero',
    bubble: null,
    state: null,
    colors: ["#f4f7f8", "#eceff3"] as [string, string]
  },
  {
    id: 'wake',
    bubble: null,
    state: 'listening' as AgentState,
    colors: ["#f4f7f8", "#eceff3"] as [string, string]
  },
  {
    id: 'music',
    bubble: "play some Drake",
    state: 'listening' as AgentState,
    colors: ["#f4f7f8", "#eceff3"] as [string, string]
  },
  {
    id: 'search',
    bubble: "search google for latest space news",
    state: 'thinking' as AgentState,
    colors: ["#eaf9ff", "#2dd4ff"] as [string, string]
  },
  {
    id: 'apps',
    bubble: null,
    state: 'talking' as AgentState,
    colors: ["#ecfff9", "#5ef2c5"] as [string, string]
  },
  {
    id: 'quiet',
    bubble: null,
    state: null,
    colors: ["#f4f7f8", "#eceff3"] as [string, string]
  },
  {
    id: 'roadmap',
    bubble: null,
    state: null,
    colors: ["#f4f7f8", "#eceff3"] as [string, string]
  },
  {
    id: 'details',
    bubble: null,
    state: null,
    colors: ["#f4f7f8", "#eceff3"] as [string, string]
  }
];

function Website() {
  const [activeIdx, setActiveIdx] = useState(0);
  const [windowHeight, setWindowHeight] = useState(1000);
  const [windowWidth, setWindowWidth] = useState(1440);
  const audioRef = useRef<HTMLAudioElement>(null);
  const [isPlaying, setIsPlaying] = useState(false);
  const [downloadUrl, setDownloadUrl] = useState(RELEASES_URL);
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
  
  // Keep the hero orb in the clear space between the composer line and the
  // scroll cue, not pressed against either edge.
  const heroOrbSize = Math.min(290, Math.max(230, windowHeight * 0.31));
  const startY = 32 + heroOrbSize / 2 - windowHeight * 0.33;
  const scrolledOrbSize = windowWidth < 760 ? 112 : 140;
  const orbSize = useTransform(scrollY, [0, scrollDistance], [heroOrbSize, scrolledOrbSize]);
  const orbY = useTransform(scrollY, [0, scrollDistance], [startY, 0]);
  const bubbleBottom = useTransform(orbSize, (size) => 32 + Number(size) + 24);
  const auraOpacity = useTransform(scrollY, [0, scrollDistance * 0.8], [1, 0]);

  return (
    <div className="min-h-screen relative overflow-x-hidden bg-[var(--bg-color)] font-sans selection:bg-black selection:text-white dark:selection:bg-white dark:selection:text-black transition-colors duration-350">
      <div className="grain-overlay" />
      <AmbientDots />
      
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
        <div className="flex items-center gap-3 sm:gap-6 text-sm font-medium text-black/70 dark:text-white/80">
          <button 
            onClick={() => setView(view === 'home' ? 'changelog' : 'home')}
            className={`flex hover:text-black dark:hover:text-white transition-colors cursor-pointer text-sm border-none bg-transparent items-center h-8 ${
              view === 'changelog' 
                ? 'text-black dark:text-white font-semibold' 
                : 'text-black/70 dark:text-white/80'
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
            className="w-8 h-8 rounded-full hover:bg-black/5 dark:hover:bg-white/5 transition-colors cursor-pointer text-black/75 dark:text-white/80 hover:text-black dark:hover:text-white border-none bg-transparent flex items-center justify-center"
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
            <motion.div className="orb-aura" aria-hidden="true" style={{ opacity: auraOpacity }} />
            <Suspense fallback={<div className="w-full h-full rounded-full bg-black/[0.03] animate-pulse" />}>
              <Orb
                className="orb-canvas w-full h-full"
                colors={SECTIONS[activeIdx].colors}
                agentState={SECTIONS[activeIdx].state}
                cells={activeIdx === 0 ? 37 : 28}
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

      <main className="relative w-full">
        {view === 'home' ? (
          <>
            {/* 1. Hero Section */}
            <motion.section 
              className="min-h-screen flex flex-col items-center justify-start pt-[15vh] relative z-10"
          onViewportEnter={() => setActiveIdx(0)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <div className="hero-field" aria-hidden="true">
            <GradientASCII
              colors={
                theme === 'light'
                  ? ['#0e7490', '#bae6fd', '#38bdf8', '#0f172a']
                  : ['#020617', '#0e7490', '#67e8f9', '#f8fafc']
              }
              shape="rise"
              characters=" .:-=+*#%@"
              cellSize={16}
              density={0.7}
              glyphOpacity={0.7}
              gradientOpacity={theme === 'light' ? 0.42 : 0.6}
              glow={0.1}
              flicker={0.08}
              softness={0.8}
              scale={0.85}
              flow={0.35}
              speed={0.45}
              grain={0.03}
              variation={1}
              mouseInteraction={false}
              clickEffect="none"
              intro
              lightMode={theme === 'light'}
              style={{ transform: "scaleY(-1)" }}
            />
          </div>

          <motion.div
            initial="hidden"
            animate="visible"
            className="relative z-10 text-center"
          >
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

          </motion.div>
          
          <motion.div 
            className="absolute bottom-12 z-10 opacity-30 flex flex-col items-center gap-2"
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
          className="chapter px-6"
          onViewportEnter={() => setActiveIdx(1)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <AsciiField />
          <div className="chapter-inner wake-grid">
            <motion.div
              className="wake-story"
              initial={{ opacity: 0, y: 18 }}
              whileInView={{ opacity: 1, y: 0 }}
              viewport={{ margin: "-20% 0px -20% 0px" }}
              transition={{ duration: 0.65 }}
            >
              <p className="chapter-rail">jen / wake</p>
              <h2 className="chapter-title chapter-title-left">Hey Jen.</h2>
              <p className="chapter-sub chapter-sub-left">
                That is the whole interface. Say it from anywhere, then ask, open, or play. No window to find, no chat to open.
              </p>
              <div className="mt-7 flex flex-wrap gap-2">
                <span className="chapter-chip"><i /> Wake word on</span>
                <span className="chapter-chip">Ctrl + Shift + R</span>
              </div>
            </motion.div>

            <motion.div
              className="wake-panel"
              initial={{ opacity: 0, y: 22, scale: 0.985 }}
              whileInView={{ opacity: 1, y: 0, scale: 1 }}
              viewport={{ margin: "-15% 0px -15% 0px" }}
              transition={{ duration: 0.75, delay: 0.08 }}
            >
              <div className="wake-dock">
                <p className="app-rail">listening</p>
                <div className="app-suggestions">
                  <span className="app-suggestion">Open Notepad</span>
                  <span className="app-suggestion">Weather in Tokyo</span>
                </div>
                <div className="app-composer">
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

        {/* 4. Showcase: Commands across the desktop */}
        <motion.section
          className="min-h-screen flex items-center justify-center relative z-10 px-6 py-16"
          onViewportEnter={() => setActiveIdx(4)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <motion.div
            className="w-full max-w-[1280px]"
            initial={{ opacity: 0 }}
            whileInView={{ opacity: 1 }}
            viewport={{ margin: "-20% 0px -20% 0px" }}
            transition={{ duration: 0.5 }}
          >
            <CommandCollage />
          </motion.div>
        </motion.section>

        {/* 5. Quiet layer */}
        <motion.section
          id="quiet"
          className="chapter chapter-quiet px-6"
          onViewportEnter={() => setActiveIdx(5)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <AsciiField />
          <div className="chapter-inner text-center quiet-inner">
            <motion.div
              initial={{ opacity: 0, y: 16 }}
              whileInView={{ opacity: 1, y: 0 }}
              viewport={{ margin: "-20% 0px -20% 0px" }}
              transition={{ duration: 0.6 }}
            >
              <p className="chapter-rail">jen / quiet</p>
              <h2 className="chapter-title">Nothing to open.</h2>
              <p className="chapter-sub">
                No app window. No chat. No tab. Jen waits in the tray, hears one phrase, and gets out of the way.
              </p>
              <div className="quiet-line" aria-label="Jen lives in the tray, wakes on Hey Jen, or opens with Ctrl Shift R">
                <span>in the tray</span>
                <i />
                <span>“Hey Jen”</span>
                <i />
                <span>Ctrl + Shift + R</span>
              </div>
            </motion.div>
          </div>
        </motion.section>

        {/* 6. Roadmap Section */}
        <motion.section
          id="roadmap"
          className="chapter chapter-next px-6"
          onViewportEnter={() => setActiveIdx(6)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <AsciiField />
          <div className="chapter-inner">
            <motion.div
              className="text-center"
              initial={{ opacity: 0, y: 16 }}
              whileInView={{ opacity: 1, y: 0 }}
              viewport={{ margin: "-20% 0px -20% 0px" }}
              transition={{ duration: 0.6 }}
            >
              <p className="chapter-rail">jen / next</p>
              <h2 className="chapter-title">What&apos;s next.</h2>
              <p className="chapter-sub">
                The same one sentence, reaching further.
              </p>
            </motion.div>

            <motion.div
              className="next-ledger"
              initial={{ opacity: 0, y: 20 }}
              whileInView={{ opacity: 1, y: 0 }}
              viewport={{ margin: "-15% 0px -15% 0px" }}
              transition={{ duration: 0.7, delay: 0.05 }}
            >
              {NEXT_STEPS.map((step, index) => (
                <motion.div
                  key={step.prompt}
                  className="next-row"
                  initial={{ opacity: 0, y: 12 }}
                  whileInView={{ opacity: 1, y: 0 }}
                  viewport={{ margin: "-10% 0px -10% 0px" }}
                  transition={{ duration: 0.45, delay: index * 0.05 }}
                >
                  <p className="next-prompt">“{step.prompt}”</p>
                  <div className="next-outcome">
                    <p>{step.title}</p>
                    <span>{step.body}</span>
                  </div>
                </motion.div>
              ))}
            </motion.div>
          </div>
        </motion.section>

        {/* 7. Native details */}
        <motion.section
          id="details"
          className="chapter chapter-details px-6"
          onViewportEnter={() => setActiveIdx(7)}
          viewport={{ margin: "-50% 0px -50% 0px" }}
        >
          <AsciiField />
          <div className="chapter-inner details-inner">
            <motion.div
              className="text-center"
              initial={{ opacity: 0, y: 18 }}
              whileInView={{ opacity: 1, y: 0 }}
              viewport={{ margin: "-20% 0px -20% 0px" }}
              transition={{ duration: 0.65 }}
            >
              <p className="chapter-rail">jen / native</p>
              <h2 className="chapter-title">Native, by design.</h2>
              <p className="chapter-sub">
                Not a website in a window. A small Windows app built in Rust on{" "}
                <a
                  href="https://github.com/anomalyco/rune"
                  target="_blank"
                  rel="noopener noreferrer"
                  className="chapter-link"
                >
                  Rune
                </a>.
              </p>
              <p className="details-meta">Windows 10/11 · 64-bit · one installer · models on first run</p>
            </motion.div>

            <div className="details-facts">
              <div className="detail-fact">
                <strong>23 MB</strong>
                <p>The whole shell. No browser inside.</p>
              </div>
              <div className="detail-fact">
                <strong>0</strong>
                <p>Model calls for apps, media, volume and keys.</p>
              </div>
              <div className="detail-fact">
                <strong>local</strong>
                <p>Wake word and speech stay on your PC. Cloud only when asked.</p>
              </div>
              <div className="detail-fact">
                <strong>native</strong>
                <p>Rust + Rune. No WebView, no browser tab.</p>
              </div>
            </div>
          </div>
        </motion.section>

        <footer className="ascii-footer">
          <div className="ascii-footer-art">
            <GradientASCII
              colors={
                theme === 'light'
                  ? ['#0e7490', '#bae6fd', '#38bdf8', '#0f172a']
                  : ['#020617', '#0e7490', '#67e8f9', '#f8fafc']
              }
              shape="rise"
              characters=" .:-=+*#%@"
              cellSize={14}
              density={0.8}
              glyphOpacity={0.9}
              gradientOpacity={theme === 'light' ? 0.72 : 1}
              glow={0.22}
              flicker={0.12}
              softness={0.65}
              scale={0.85}
              flow={0.45}
              speed={0.7}
              grain={0.04}
              variation={2}
              mouseInteraction
              clickEffect="wave"
              intro
              lightMode={theme === 'light'}
            />
          </div>

          <div className="ascii-footer-meta">
            <span>© 2026 Jen · public beta</span>
            <div className="ascii-footer-links">
              <button type="button" onClick={() => setView('changelog')}>Changelog</button>
              <a href={GITHUB_URL} target="_blank" rel="noopener noreferrer">GitHub</a>
              <a href={RELEASES_URL} target="_blank" rel="noopener noreferrer">Releases</a>
            </div>
          </div>

          <div className="ascii-footer-cta">
            <p className="chapter-rail">jen / ready</p>
            <h2 className="chapter-title">your pc<br />is all ears.</h2>
            <p className="chapter-sub">
              One installer. Models and speech arrive on first run.
            </p>
            <div className="app-closing-actions download-actions">
              <a href={downloadUrl} className="app-download-primary">
                <Monitor className="w-4 h-4" />
                Download for Windows
              </a>
              <a href={GITHUB_URL} className="app-download-ghost">
                <Github className="w-4 h-4" />
                View source
              </a>
            </div>
            <p className="app-closing-meta">Windows 10/11 · 64-bit · public beta</p>
          </div>
        </footer>
          </>
        ) : (
          <ChangelogView onBack={() => setView('home')} />
        )}
      </main>
    </div>
  );
}

function CommandCollage() {
  const reduce = useReducedMotion();
  const reveal = (delay: number) =>
    reduce
      ? {
          initial: { opacity: 0 },
          whileInView: { opacity: 1 },
          viewport: { once: true, margin: "-10% 0px -10% 0px" },
          transition: { duration: 0.2, delay },
        }
      : {
          initial: { opacity: 0, scale: 0.92, y: 24 },
          whileInView: { opacity: 1, scale: 1, y: 0 },
          viewport: { once: true, margin: "-10% 0px -10% 0px" },
          transition: { type: "spring" as const, stiffness: 170, damping: 26, delay },
        };

  return (
    <div
      className="collage"
      role="img"
      aria-label="Jen acting across six apps from spoken commands: a note, a reminder, the weather, music, files and the volume"
    >
      <motion.div className="collage-slot collage-notepad" {...reveal(0.02)}>
        <div className="collage-window">
          <div className="collage-window-head">
            <span className="collage-window-dot" />
            notepad
          </div>
          <div className="collage-note">
            <p className="collage-note-title">tomorrow</p>
            <p>— send the invoice</p>
            <p>— book the 9:30 call</p>
            <p>— pick up the package</p>
          </div>
          <span className="collage-command">“type tomorrow’s list”</span>
        </div>
      </motion.div>

      <motion.div className="collage-slot collage-weather" {...reveal(0.12)}>
        <div className="collage-window">
          <div className="collage-window-head">
            <span className="collage-window-dot warm" />
            weather
          </div>
          <p className="collage-temp">18°</p>
          <p className="collage-place">Tokyo · clear</p>
          <span className="collage-command">“weather in Tokyo”</span>
        </div>
      </motion.div>

      <motion.div className="collage-slot collage-reminders" {...reveal(0.22)}>
        <div className="collage-window">
          <div className="collage-window-head">
            <span className="collage-window-dot mint" />
            reminders
          </div>
          <div className="collage-reminder">
            <span>Call mom</span>
            <small>today, 6:00</small>
          </div>
          <div className="collage-reminder">
            <span>Book the 9:30</span>
            <small>tomorrow</small>
          </div>
          <span className="collage-command">“remind me at six”</span>
        </div>
      </motion.div>

      <motion.div className="collage-slot collage-now-playing" {...reveal(0.32)}>
        <div className="collage-window">
          <div className="collage-window-head">
            <span className="collage-window-dot lilac" />
            now playing
          </div>
          <div className="collage-track">
            <img src={`${import.meta.env.BASE_URL}gods-plan.jpg`} alt="" className="collage-cover" />
            <div>
              <p>God&apos;s Plan</p>
              <small>Drake · Scorpion</small>
            </div>
          </div>
          <div className="collage-progress"><i /></div>
          <span className="collage-command">“play some Drake”</span>
        </div>
      </motion.div>

      <motion.div className="collage-slot collage-files" {...reveal(0.42)}>
        <div className="collage-window">
          <div className="collage-window-head">
            <span className="collage-window-dot warm" />
            downloads
          </div>
          <div className="collage-file"><span>invoice.pdf</span><small>2.4 MB</small></div>
          <div className="collage-file"><span>meeting-notes.md</span><small>18 KB</small></div>
          <div className="collage-file"><span>jen-setup.exe</span><small>23 MB</small></div>
          <span className="collage-command">“find the invoice”</span>
        </div>
      </motion.div>

      <motion.div className="collage-slot collage-volume" {...reveal(0.52)}>
        <div className="collage-window collage-osd">
          <div className="collage-osd-head">
            <span>volume</span>
            <strong>42</strong>
          </div>
          <div className="collage-slider"><i /></div>
          <span className="collage-command">“turn it down”</span>
        </div>
      </motion.div>
    </div>
  );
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
    version: "v0.4b",
    date: "August 8, 2026",
    tagline: "Live dictation, spoken replies and a calmer shell",
    isLatest: true,
    categories: [
      {
        title: "Features",
        items: [
          "Live Dictation: Speak into the active app with word-by-word transcription and natural punctuation pauses.",
          "Spoken Replies: Edge TTS reads replies aloud, with a short wake-word greeting.",
          "Noise-resistant Wake: RMS gating and multi-frame verification keep coughs and room noise from waking Jen.",
          "Settings Rework: Model downloads, speech and shortcut controls now sit in one cleaner panel."
        ]
      },
      {
        title: "Improvements",
        items: [
          "Orb Polish: The orb is centred and now enters with a smoother 3D motion."
        ]
      },
      {
        title: "Bug Fixes",
        items: [
          "Settings Dragging: The settings window can be dragged normally again."
        ]
      }
    ]
  },
  {
    version: "v0.3.1b",
    date: "May 19, 2026",
    tagline: "Auto-Update Engine & Suffix Normalization",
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
  const latest = CHANGELOG_DATA[0];

  return (
    <motion.div
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.6, ease: [0.22, 1, 0.36, 1] }}
      className="changelog-page"
    >
      <div className="changelog-inner">
        <button type="button" onClick={onBack} className="changelog-back">
          <ArrowLeft className="w-3.5 h-3.5" />
          Back to home
        </button>

        <header className="changelog-head">
          <p className="chapter-rail">jen / changelog</p>
          <h1>Changelog<span>.</span></h1>
          <p>
            Release notes for Jen. Latest is <strong>{latest.version}</strong>.
          </p>
        </header>

        <div className="changelog-feed">
          {CHANGELOG_DATA.map((release) => (
            <article
              key={release.version}
              id={`release-${release.version.replace(/\s+/g, "-")}`}
              className="release"
            >
              <div className="release-head">
                <div className="release-title">
                  <span className="release-tag">{release.version}</span>
                  {release.isLatest && (
                    <span className="release-latest"><i /> latest</span>
                  )}
                </div>
                <span className="release-date">{release.date}</span>
              </div>

              <h2>{release.tagline}</h2>

              <div className="release-categories">
                {release.categories.map((category) => (
                  <section key={category.title} className="release-category">
                    <h3 className={`release-cat release-cat-${category.title.toLowerCase().replace(/\s+/g, "-")}`}>
                      <i />
                      {category.title}
                    </h3>
                    <ul>
                      {category.items.map((item, index) => {
                        const parts = item.split(":");
                        return (
                          <li key={index}>
                            {parts.length > 1 ? (
                              <>
                                <strong>{parts[0]}</strong>
                                <span>{parts.slice(1).join(":")}</span>
                              </>
                            ) : (
                              <span>{item}</span>
                            )}
                          </li>
                        );
                      })}
                    </ul>
                  </section>
                ))}
              </div>
            </article>
          ))}
        </div>

        <footer className="changelog-footer">
          <span>jen / public beta</span>
          <div>
            <button type="button" onClick={onBack}>Home</button>
            <a href={GITHUB_URL} target="_blank" rel="noopener noreferrer">GitHub</a>
            <a href={RELEASES_URL} target="_blank" rel="noopener noreferrer">Releases</a>
          </div>
        </footer>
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
