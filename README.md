<p align="center">
  <img src="docs/banner.png" alt="Volti" width="640">
</p>

<p align="center">
  <b>A bateria de todos os seus aparelhos sem fio, ao lado do relógio do Windows.</b>
</p>

<p align="center">
  <a href="https://github.com/TutsGita/Volti/releases/latest"><img alt="Baixar" src="https://img.shields.io/github/v/release/TutsGita/Volti?label=baixar&color=bd93f9"></a>
  <img alt="Windows 10 e 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-50fa7b">
  <img alt="Licença AGPL-3.0" src="https://img.shields.io/badge/licen%C3%A7a-AGPL--3.0-ff79c6">
</p>

<p align="center">
  <img src="docs/preview-panel.png" alt="Painel do Volti 1.1: layouts Mesa de som, Painel de jogo e Painel de embarque, e a aba Aparência" width="100%">
</p>

## Recursos

- 🔋 **Tudo num lugar só**: mouse, headset, fones Bluetooth, controles e periféricos Razer, Logitech e HyperX.
- 🎛️ **Três layouts**: Mesa de som (medidores de LED), Painel de jogo (blocos com número grande) ou Painel de embarque (tabela por hora em que a bateria acaba). Escolha na primeira abertura e troque em Aparência.
- 🔔 **Aviso de bateria baixa** com limites próprios para cada aparelho, e **não perturbe em jogo** para segurar os avisos em tela cheia.
- 📈 **Gráfico das últimas 24 horas** e previsão de quando a bateria vai acabar.
- 🖱️ **Bandeja do Windows**: um ícone por aparelho, ou um único ícone com a menor bateria, no estilo anel, número ou pilha.
- 🚀 **Inicia com o Windows** em segundo plano, sem abrir janelas.
- 🎨 **25 temas**, com tema automático que segue o modo claro/escuro do Windows, e três idiomas (português, inglês e chinês).
- 🔒 Sem telemetria. Tudo fica no seu computador.

## Download

Baixe a versão mais recente em **[Releases](https://github.com/TutsGita/Volti/releases/latest)**:

| Arquivo | Para quem |
| --- | --- |
| `Volti-x.y.z-Setup.exe` | Instala para o seu usuário, com atalho no menu Iniciar. Não precisa de administrador. |
| `Volti-x.y.z-portable.zip` | Versão portátil. Extraia a pasta inteira e abra `Volti.exe`. |

Requer Windows 10 ou 11 com .NET Framework 4.8 (já incluso no Windows).

## Uso rápido

1. Abra o **Volti**. Na primeira vez o painel aparece sozinho e pede para você escolher o layout.
2. Clique em **Detectar dispositivos** (ou F5) se algum aparelho não aparecer.
3. Clique num aparelho para ver embaixo o gráfico, ajustar os alertas, renomear ou escolher se ele aparece na bandeja.
4. Em **Configurações**, ligue **Iniciar com o Windows** e, se preferir, o **ícone único na bandeja**. Layout e tema ficam em **Aparência**.

Fechar o painel não para o monitoramento: o Volti continua na bandeja. Para sair, clique com o botão direito no ícone e escolha **Sair**.

## Aparelhos compatíveis

| Tipo | Aparelhos |
| --- | --- |
| Bluetooth | Qualquer aparelho que informe a bateria ao Windows (fones, caixas de som, teclados, mouses) |
| Logitech | Receptores Unifying, Bolt e Lightspeed, cabo e Bluetooth (HID++ 2.0) · *experimental* |
| PlayStation | DualShock 4 e DualSense, por cabo ou Bluetooth · *experimental* |
| Xbox e outros XInput | Nível aproximado (vazio, baixo, médio, cheio) |
| Razer | Qualquer periférico que mostre bateria no Synapse 3 ou 4 (mantenha o Synapse aberto) |
| HyperX | Cloud Stinger 2, Cloud Stinger Core, Pulsefire Haste 2 · Stinger PS4 original só é detectado |
| JBL | Quantum 650 e Quantum 910 Wireless |
| Receptores 2.4 GHz | DELUX M800 Mini e M600 Pro, Attack Shark R1/X6/X11/X11 SE, Rapoo MT760 Mini |

Os leitores marcados como experimentais e os de modelos específicos ainda aguardam teste com o aparelho físico. Se o seu aparelho não aparecer, [abra uma issue](https://github.com/TutsGita/Volti/issues).

## Compilar

No Windows, sem dependências extras:

```powershell
.\scripts\test.ps1     # testes
.\scripts\build.ps1    # gera build\Volti
.\scripts\package.ps1  # instalador, zip portátil e checksums (requer Inno Setup 6)
```

No Linux ou macOS com Mono, `sh scripts/check.sh` compila e roda os testes, e `sh scripts/portable.sh` gera o zip portátil (requer MinGW). Cada push também gera o zip portátil no GitHub Actions.

## Licença e créditos

O Volti é software livre sob a **[GNU AGPL 3.0](LICENSE)** (`AGPL-3.0-only`). Quem redistribuir deve oferecer o código-fonte correspondente.

Os ícones de aparelhos vêm do [MingCute](https://github.com/mingcute-design/mingcute-icons) (Apache 2.0, licença em `assets/LICENSE-MingCute.txt`). Protocolos e referências de Joule, OpenMouse, Halo Battery, HyperBatteryMonitor, Solaar, Linux `hid-playstation`, Razer Battery Widget, Dracula e outros estão creditados em **[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)**.

Histórico de versões: [CHANGELOG.md](CHANGELOG.md).
