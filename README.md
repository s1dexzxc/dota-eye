![Dota Eye Demo](ww.gif)
# Dota Eye
<p>
  <img src="https://shields.io" alt="Release">
  <img src="https://shields.io" alt="Downloads">
  <img src="https://shields.io" alt="Platform">
  <img src="https://shields.io" alt="Rust">
</p>



Интерактивный ASCII-оверлей для второго монитора на Rust. Реагирует на движение курсора, APM клавиатуры, системный звук и события матча в Dota 2 через Game State Integration (GSI).

## Возможности
- **Слежение за курсором:** плавно отслеживает позицию мыши на всех мониторах.
- **Интеграция с Dota 2 (GSI):** имя героя, полоса HP, убийства, добитые крипы (`LH/DN`), таймер матча, серии убийств (от `Double Kill` до `Rampage`), эффект ярости и тряски при уроне/фрагах, закрытие век при смерти и таймеры рун.
- **Реакция на звук:** радужка и аура пульсируют в такт музыке и звукам системы.
- **Кастомизация:** 7 цветовых тем, сворачиваемые панели интерфейса и встроенный `[DEMO]`-режим (`T`).
- **Автонастройка:** автоматически находит Steam / Dota 2 на Windows и создаёт нужный `.cfg` файл при запуске.

## Запуск (Windows)
1. Скачайте `ascii_eye.exe` из раздела [Releases](../../releases) и запустите его.
2. Перетащите окно на второй монитор и нажмите `F11` (или сделайте двойной клик) для полноэкранного режима без рамок.
3. Нажмите `[DEMO]` в нижней панели, чтобы сразу протестировать анимации без захода в игру.

---

# Dota Eye (EN)

ASCII overlay for a second monitor written in Rust. Reacts to cursor movement, keyboard APM, system audio, and live Dota 2 match events via Game State Integration (GSI).

## Features
- **Eye Tracking:** Follows cursor position across monitors.
- **Dota 2 GSI:** Live hero name, HP bar, kills, CS (`LH/DN`), match timer, killstreaks (`Double Kill` to `Rampage`), damage/kill rage effects, death lid animation, and rune timers.
- **Audio Reactive:** Iris and aura pulse to system audio output.
- **Customization:** 7 color themes, collapsible HUD panels, and built-in `[DEMO]` mode (`T`).
- **Auto-Setup:** Finds Steam / Dota 2 on Windows and writes the GSI config automatically on startup.

## Usage
1. Download `ascii_eye.exe` from [Releases](../../releases) and run it.
2. Move the window to your second monitor and press `F11` (or double-click) for borderless fullscreen.
3. Click `[DEMO]` in the bottom bar to preview animations immediately.

## Build from Source
```bash
cargo build --release
