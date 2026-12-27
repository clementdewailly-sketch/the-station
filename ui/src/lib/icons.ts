// Icônes de l'app (Lucide, licence ISC), importées une par une.

import type { Component } from "svelte";
import House from "@lucide/svelte/icons/house";
import Users from "@lucide/svelte/icons/users";
import IdCard from "@lucide/svelte/icons/id-card";
import Swords from "@lucide/svelte/icons/swords";
import FlaskConical from "@lucide/svelte/icons/flask-conical";
import Sparkles from "@lucide/svelte/icons/sparkles";
import Trophy from "@lucide/svelte/icons/trophy";
import Settings from "@lucide/svelte/icons/settings";
import Search from "@lucide/svelte/icons/search";
import X from "@lucide/svelte/icons/x";
import Check from "@lucide/svelte/icons/check";
import ArrowLeft from "@lucide/svelte/icons/arrow-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronUp from "@lucide/svelte/icons/chevron-up";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import Info from "@lucide/svelte/icons/info";
import Plus from "@lucide/svelte/icons/plus";
import Minus from "@lucide/svelte/icons/minus";
import Pencil from "@lucide/svelte/icons/pencil";
import Trash from "@lucide/svelte/icons/trash";
import RefreshCw from "@lucide/svelte/icons/refresh-cw";
import Download from "@lucide/svelte/icons/download";
import Smartphone from "@lucide/svelte/icons/smartphone";
import ScanQrCode from "@lucide/svelte/icons/scan-qr-code";
import Upload from "@lucide/svelte/icons/upload";
import ScanEye from "@lucide/svelte/icons/scan-eye";
import Palette from "@lucide/svelte/icons/palette";
import Eye from "@lucide/svelte/icons/eye";
import EyeOff from "@lucide/svelte/icons/eye-off";
import LayoutGrid from "@lucide/svelte/icons/layout-grid";
import List from "@lucide/svelte/icons/list";
import Star from "@lucide/svelte/icons/star";
import Target from "@lucide/svelte/icons/target";
import BookOpen from "@lucide/svelte/icons/book-open";
import Newspaper from "@lucide/svelte/icons/newspaper";
import ExternalLink from "@lucide/svelte/icons/external-link";
import Database from "@lucide/svelte/icons/database";
import Lock from "@lucide/svelte/icons/lock";
import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
import Skull from "@lucide/svelte/icons/skull";
import Crosshair from "@lucide/svelte/icons/crosshair";
import Zap from "@lucide/svelte/icons/zap";
import Shield from "@lucide/svelte/icons/shield";
import Heart from "@lucide/svelte/icons/heart";
import Clock from "@lucide/svelte/icons/clock";
import Calendar from "@lucide/svelte/icons/calendar";
import Monitor from "@lucide/svelte/icons/monitor";
import Save from "@lucide/svelte/icons/save";
import Undo2 from "@lucide/svelte/icons/undo-2";
import Play from "@lucide/svelte/icons/play";
import Link from "@lucide/svelte/icons/link";
import UserPlus from "@lucide/svelte/icons/user-plus";
import Image from "@lucide/svelte/icons/image";
import Maximize2 from "@lucide/svelte/icons/maximize-2";
import Minimize2 from "@lucide/svelte/icons/minimize-2";
import Gauge from "@lucide/svelte/icons/gauge";
import Hourglass from "@lucide/svelte/icons/hourglass";
import Ticket from "@lucide/svelte/icons/ticket";
import TrainFront from "@lucide/svelte/icons/train-front";
import Wrench from "@lucide/svelte/icons/wrench";
import Move from "@lucide/svelte/icons/move";
import Pin from "@lucide/svelte/icons/pin";
import Archive from "@lucide/svelte/icons/archive";
import MapIcon from "@lucide/svelte/icons/map";
import MapPin from "@lucide/svelte/icons/map-pin";
import Puzzle from "@lucide/svelte/icons/puzzle";
import Sun from "@lucide/svelte/icons/sun";
import Moon from "@lucide/svelte/icons/moon";
import Gem from "@lucide/svelte/icons/gem";
import ArrowRight from "@lucide/svelte/icons/arrow-right";
import Recycle from "@lucide/svelte/icons/recycle";
import Orbit from "@lucide/svelte/icons/orbit";
import Sigma from "@lucide/svelte/icons/sigma";
import Coins from "@lucide/svelte/icons/coins";
import Dices from "@lucide/svelte/icons/dices";
import ArrowUpDown from "@lucide/svelte/icons/arrow-up-down";
import WandSparkles from "@lucide/svelte/icons/wand-sparkles";
import Share2 from "@lucide/svelte/icons/share-2";
import Copy from "@lucide/svelte/icons/copy";
import Pause from "@lucide/svelte/icons/pause";
import StepBack from "@lucide/svelte/icons/step-back";
import StepForward from "@lucide/svelte/icons/step-forward";
import SkipBack from "@lucide/svelte/icons/skip-back";
import SkipForward from "@lucide/svelte/icons/skip-forward";
import Flag from "@lucide/svelte/icons/flag";
import Ellipsis from "@lucide/svelte/icons/ellipsis";

export const icons = {
  home: House,
  characters: Users,
  teams: Flag,
  account: IdCard,
  endgame: Swords,
  simulation: FlaskConical,
  warps: Sparkles,
  achievements: Trophy,
  settings: Settings,
  search: Search,
  close: X,
  check: Check,
  back: ArrowLeft,
  right: ChevronRight,
  left: ChevronLeft,
  up: ChevronUp,
  down: ChevronDown,
  info: Info,
  plus: Plus,
  minus: Minus,
  edit: Pencil,
  delete: Trash,
  refresh: RefreshCw,
  download: Download,
  upload: Upload,
  phone: Smartphone,
  receive: ScanQrCode,
  scan: ScanEye,
  palette: Palette,
  show: Eye,
  hide: EyeOff,
  grid: LayoutGrid,
  list: List,
  star: Star,
  target: Target,
  guide: BookOpen,
  external: ExternalLink,
  news: Newspaper,
  data: Database,
  lock: Lock,
  customize: SlidersHorizontal,
  boss: Skull,
  weakness: Crosshair,
  energy: Zap,
  shield: Shield,
  heart: Heart,
  time: Clock,
  calendar: Calendar,
  screen: Monitor,
  save: Save,
  undo: Undo2,
  play: Play,
  link: Link,
  adduser: UserPlus,
  image: Image,
  wide: Maximize2,
  narrow: Minimize2,
  gauge: Gauge,
  turns: Hourglass,
  ticket: Ticket,
  train: TrainFront,
  upgrade: Wrench,
  move: Move,
  orbit: Orbit,
  universe: Dices,
  currency: Coins,
  equation: Sigma,
  swap: ArrowUpDown,
  suggest: WandSparkles,
  curio: Gem,
  relics: Gem,
  to: ArrowRight,
  recycle: Recycle,
  share: Share2,
  copy: Copy,
  pause: Pause,
  before: StepBack,
  after: StepForward,
  earlier: SkipBack,
  later: SkipForward,
  more: Ellipsis,
  pin: Pin,
  map: MapIcon,
  place: MapPin,
  puzzle: Puzzle,
  day: Sun,
  night: Moon,
  aside: Archive,
  jade: Gem,
} satisfies Record<string, Component<any>>;

export type IconName = keyof typeof icons;
