<div align="center">
  <h1>Dota Eye</h1>
  <p><b>Интерактивный ASCII-оверлей для второго монитора на Rust</b></p>
  <p>Реагирует на события Dota 2, движение мыши, APM и системный звук</p>
  <br>
  <img src="ww.gif" alt="Dota Eye Demo" width="750">
</div>

---

## Возможности
- **Реакция на игру:** отображение живого КДА, золота, HP, таймера рун и эффектов при сериях убийств.
- **Отслеживание ввода:** плавное слежение зрачка за курсором на всех экранах и счётчик APM.
- **Аудио-реактивность:** пульсация радужки и ауры в такт музыке или звукам из игры.
- **Настройка вида:** 7 цветовых тем, сворачиваемые панели HUD и тестовый режим `[DEMO]` по клавише `T`.
- **Автонастройка:** программа сама находит папку Steam и создаёт конфиг интеграции при старте.

## Быстрый старт (Windows)
1. Скачайте файл `ascii_eye.exe` со страницы релизов и запустите его.
2. Перетащите окно на второй экран и нажмите `F11` (или сделайте двойной клик) для полноэкранного режима.
3. Нажмите `[DEMO]` в нижней панели, чтобы проверить анимации без запуска матча.
  
## Безопасность и VAC
- **100% безопасно для аккаунта:** программа использует официальный интерфейс **Dota 2 Game State Integration (GSI)**, не читает память процесса `dota2.exe` и не вмешивается в файлы игры.
- **Открытая сборка:** релизный `.exe` компилируется автоматически серверами GitHub Actions прямо из исходного кода этого репозитория.

---

## English Overview
An interactive ASCII overlay for a second monitor written in Rust that reacts to mouse movement, keyboard APM, system audio, and live match events.

### Key Features
- **Live Match Sync:** tracks hero stats, KDA, last hits, rune timers, and damage or killstreak visuals.
- **Input & Audio:** follows your cursor across monitors and pulses with system sound output.
- **Customization:** includes 7 color themes, collapsible panels, automatic config setup, and a built-in `[DEMO]` mode (`T`).

### Usage & Build
1. Grab `ascii_eye.exe` from the Releases tab, move it to your second display, and press `F11`.
2. To compile manually, run `cargo build --release` in the project root.
   
## Security & Anti-Cheat
- **100% VAC Safe:** uses official **Dota 2 Game State Integration (GSI)** over localhost without reading game memory or injecting DLLs.
- **Transparent Builds:** release binaries are compiled automatically via GitHub Actions directly from the public source code.
