# Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

## What is signed

Only the Windows installer (`.msi`) published in the [Releases](https://github.com/nickmaglowsch/deadlock-companion/releases) of this repository, and the application executable inside it (`deadlock-companion.exe`).
Every signed file is built by GitHub Actions from the source code in this repository ([`.github/workflows/release.yml`](.github/workflows/release.yml)), on GitHub-hosted runners, without manual steps.
The repository contains no proprietary components; third-party dependencies are open source (Rust crates and npm packages listed in `Cargo.lock` and `package-lock.json`).

## Team roles

| Role | Members |
|---|---|
| Committers and reviewers | [nickmaglowsch](https://github.com/nickmaglowsch) |
| Approvers | [nickmaglowsch](https://github.com/nickmaglowsch) |

Every release signing request is approved manually by an approver in SignPath. All team members use multi-factor authentication on GitHub and SignPath.

## Privacy policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it, with the following exceptions, which are the program's core function:

- **Steam and Deadlock, on the same computer (read only)**: the program reads Steam's registry keys (install path, logged-in account id, whether Deadlock is running, Steam language) and Steam's `loginusers.vdf` / `libraryfolders.vdf`. With the `-condebug` launch option set by the user, it reads the game's `console.log` to know the match phase and the hero. It never reads or writes the game's memory, never injects anything, and never changes Steam's or the game's files.
- **deadlock-api.com** (`api.deadlock-api.com`, community statistics, MIT): the program requests hero, item, build and matchup statistics with only the hero and filters (rank tier, period); and, for the user's own profile, rank, match history and match analysis, the **user's own** Steam account id (and the ids of the user's own matches). Nothing about other players is requested by name; other players appear only as heroes and numbers, and nothing about them is saved. Responses are cached locally. Players can opt out at deadlock-api.com/data-privacy.
- **Clipboard**: only when the user clicks "Copiar build", the program puts a build code on the clipboard for the user to paste in the game.
- **Themes** are files in the program's own settings folder (`themes/`). They cannot use the network.
- **GitHub**: the program checks GitHub Releases for a new version (can be turned off); updates are installed only when the user clicks.

The program has no telemetry, analytics or ads, and stores its settings and cache only on the local computer.

---

# Política de assinatura de código (pt-BR)

Assinatura de código gratuita fornecida por [SignPath.io](https://about.signpath.io/), certificado da [SignPath Foundation](https://signpath.org/).

Só o instalador `.msi` das *Releases* deste repositório (e o `deadlock-companion.exe` dentro dele) é assinado, sempre gerado pelo GitHub Actions a partir deste código, e cada assinatura de release é aprovada manualmente no SignPath. Papéis: [nickmaglowsch](https://github.com/nickmaglowsch) é autor, revisor e aprovador.

**Privacidade:** o programa só lê a Steam e o Deadlock no próprio computador (registro, `loginusers.vdf`, `libraryfolders.vdf` e, com `-condebug`, o `console.log` do jogo), sem tocar no processo do jogo. Ele se comunica com o deadlock-api.com (herói e filtros e, para o seu perfil e as suas partidas, o id da **sua** conta da Steam) e com o GitHub, para saber se há versão nova. Dos outros jogadores, só heróis e números, nada salvo. O clipboard só recebe o código de build quando você clica em "Copiar build". Sem telemetria nem propaganda.
