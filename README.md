<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/hero-pt-dark.png">
    <img src="docs/hero-pt-light.png" alt="Volti: a bateria de tudo que é sem fio, ao lado do relógio. A janela lista teclado, mouse, controle, fones e headset com o nível de cada um." width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/TutsGita/Volti/releases/latest"><img src="docs/download-pt.png" alt="Baixar para Windows" width="214"></a>
</p>

<p align="center">
  <a href="https://github.com/TutsGita/Volti/releases/latest"><img alt="Versão" src="https://img.shields.io/github/v/release/TutsGita/Volti?label=vers%C3%A3o&color=8A5CF5"></a>
  <img alt="Windows 10 e 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-3d6fb6">
  <a href="LICENSE"><img alt="Licença AGPL-3.0" src="https://img.shields.io/badge/licen%C3%A7a-AGPL--3.0-5b6470"></a>
</p>

<p align="center">
  <a href="#baixar">Baixar</a> · <a href="#aparelhos">Aparelhos</a> · <a href="#como-usar">Como usar</a> · <a href="README.en.md">English</a>
</p>

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/notice-pt-dark.png">
  <img src="docs/notice-pt-light.png" alt="Aviso do Volti: Quantum 650 com 5%. Carregue agora." width="332" align="left" hspace="12">
</picture>

### Avisa antes de acabar

Você escolhe o limite de cada aparelho. Com 5%, o aviso aparece até dentro do jogo, sem roubar o clique.

<br clear="left">

O Volti também aprende o seu ritmo de uso e mostra até quando cada bateria dura: "até quinta", "cerca de 2 semanas".

## Aparelhos

| Aparelho | Como o Volti lê | Situação |
| --- | --- | --- |
| DELUX M800 Mini | Receptor USB | **Conferido em aparelho real** |
| JBL Quantum 650 | Receptor USB | **Conferido em aparelho real** |
| Fones, caixas, teclados e mouses Bluetooth | Bateria que o aparelho informa ao Windows | Aguardando confirmação |
| Logitech | Unifying, Bolt, Lightspeed, cabo e Bluetooth | Aguardando confirmação |
| PlayStation: DualShock 4 e DualSense | Cabo ou Bluetooth | Aguardando confirmação |
| Xbox e outros controles XInput | Nível aproximado: vazio, baixo, médio ou cheio | Aguardando confirmação |
| Razer | Pelo Synapse 3 ou 4 aberto | Aguardando confirmação |
| HyperX Cloud Stinger 2, Stinger Core e Pulsefire Haste 2 | Receptor USB | Aguardando confirmação |
| JBL Quantum 910 | Receptor USB | Aguardando confirmação |
| Attack Shark R1, X6, X11 e X11 SE, DELUX M600 Pro, Rapoo MT760 Mini | Receptor USB | Aguardando confirmação |

"Aguardando confirmação" quer dizer que a leitura passa nos testes com dados gravados, mas ninguém a conferiu ainda com o aparelho na mão. O HyperX Cloud Stinger original, de PS4, aparece na lista sem o nível da bateria.

Tem um desses? [Conte se funcionou](https://github.com/TutsGita/Volti/issues/new/choose). O seu não aparece? [Use o mesmo formulário](https://github.com/TutsGita/Volti/issues/new/choose).

## Como usar

1. Baixe o **Setup** e instale. Não pede administrador.
2. Ligue seus aparelhos. Eles aparecem sozinhos perto do relógio.
3. Clique no ícone para abrir a lista. Clique num aparelho para escolher quando avisar, trocar o nome ou tirar o ícone.

Nos **Ajustes** ficam o início com o Windows, os avisos, o tipo de ícone, os oito temas e o idioma: português, inglês ou chinês. A janela funciona inteira pelo teclado e com leitor de tela.

Se o ícone não aparecer, procure na setinha ao lado do relógio e arraste para fora.

## Baixar

| Arquivo | Para quem |
| --- | --- |
| [`Volti-x.y.z-Setup.exe`](https://github.com/TutsGita/Volti/releases/latest) | Instala para o seu usuário e se atualiza quando você pedir |
| [`Volti-x.y.z-portable.zip`](https://github.com/TutsGita/Volti/releases/latest) | Sem instalar: extraia a pasta e abra `Volti.exe` |

Precisa de Windows 10 (versão 1607 ou mais nova) ou 11, de 64 bits.

O programa não tem assinatura paga, então o Windows pode mostrar "editor desconhecido" na primeira vez. Para conferir o arquivo, compare o SHA-256 dele com o `SHA256SUMS.txt` da mesma página.

**Já usa o Volti 1?** Atualize pelo próprio programa. Nomes, limites e início com o Windows continuam. Saem os três layouts, o gráfico de 24 horas e parte dos temas.

## Leve

| Memória | Volti 1.1.2 | Volti 2.0 |
| --- | --- | --- |
| Só perto do relógio | 9,1 MB | **1,3 MB** |
| Com a janela aberta | 22 MB | **4 a 5 MB** |

Medido em janeiro de 2027 num Windows 11, duas vezes cada versão, com um mouse e um headset.

## Privacidade

Não há conta, anúncio nem telemetria. O nível dos aparelhos fica no seu computador. A única coisa que o Volti procura na internet é uma versão nova aqui no GitHub, no máximo uma vez por dia e só quando você abre a janela. Ele nunca instala sem o seu clique.

Os ajustes ficam em `HKEY_CURRENT_USER\Software\Volti`, e o histórico, em `%LOCALAPPDATA%\Volti`. O desinstalador deixa os dois, para o caso de você voltar. Apague-os se quiser. O histórico inclui o identificador de cada aparelho, então não publique esses arquivos.

## Compilar

Precisa do [Rust](https://rustup.rs) para Windows. Nenhuma outra biblioteca além da `windows-sys`.

```powershell
cargo test
cargo build --release
cargo run --features demo -- --devices 5   # aparelhos de exemplo
.\scripts\package.ps1                      # instalador e zips (com o Inno Setup 6)
```

O visual e as regras da interface estão em [DESIGN.md](DESIGN.md).

## Licença e créditos

O Volti é software livre sob a [GNU AGPL 3.0](LICENSE) (`AGPL-3.0-only`). Quem redistribuir precisa oferecer o código correspondente.

Os protocolos e referências de Joule, OpenMouse, Halo Battery, HyperBatteryMonitor, Solaar, Linux `hid-playstation`, Razer Battery Widget e outros estão em [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). O que mudou em cada versão está no [CHANGELOG.md](CHANGELOG.md).

<sub>As imagens são desenhadas pelo próprio Volti, com aparelhos de exemplo. As marcas citadas pertencem aos seus donos, e o Volti não tem ligação com elas.</sub>
