# Semlas signalflöde

Schemat följer koden i version 0.11.0. Ordningen är den i `Engine::process` i `src/engine.rs`, som
`Semla::process` i `src/lib.rs` anropar en gång per sampel (vänster och höger tillsammans).

- **Heldragna pilar** är ljud.
- **Streckade pilar** är styrning: de ändrar hur ett block arbetar, men inget ljud går i dem.
- **Blå block** behandlar ljudet, **orange block** styr, och **gröna** är ljud in och ut.

Samma schema som bild: [signalflode.png](signalflode.png).

```mermaid
%%{init: {"theme": "base", "themeVariables": {"lineColor": "#8fa3bf", "textColor": "#f2f5f9", "primaryColor": "#1f4e79", "primaryTextColor": "#ffffff", "primaryBorderColor": "#6fb1ee", "edgeLabelBackground": "#39424f", "clusterBkg": "#262c36", "clusterBorder": "#5b6678", "titleColor": "#f2f5f9"}}}%%
flowchart TB
    IN(["Ljud in, vänster och höger<br/>src/lib.rs"])

    subgraph HOST1["Värdens samplingsfrekvens"]
        DRIVE["1. Drive: höjer 0 till +24 dB<br/>src/engine.rs"]
        NOISE["2. Noise adderas<br/>src/noise.rs"]
        DRY["Torr signal: fördröjs<br/>lika mycket som<br/>översamplingen,<br/>0 / 69 / 76 sampel<br/>src/engine.rs"]
    end

    UP["3. Översampling upp:<br/>1×, 2× eller 4×<br/>src/oversampling.rs"]

    subgraph OS["Översamplad frekvens"]
        FILTER["4. Huvudfiltret,<br/>Model väljer ett:<br/>Clean: src/filter.rs<br/>OTA: src/ota.rs<br/>val och övertoning:<br/>src/engine.rs"]
        MODE["5. Mode och BP:<br/>blandar filtrets LP, HP<br/>och BP till en signal<br/>src/engine.rs"]
        LOWCUT["6. Low Cut:<br/>högpass 12 dB<br/>förbi vid 20 Hz<br/>src/low_cut.rs"]
        TONE["7. Tone,<br/>Tone Model väljer:<br/>Clean: src/tone.rs<br/>Ladder: src/ladder.rs<br/>förbi vid 20 kHz"]
    end

    DOWN["8. Översampling ner<br/>src/oversampling.rs"]

    subgraph HOST2["Värdens samplingsfrekvens"]
        WET["9. Våt signal:<br/>× Output ÷ Drive<br/>src/engine.rs"]
        DRYOUT["9. Torr signal: × Output<br/>src/engine.rs"]
        MIX["10. Mix: torr och våt<br/>src/engine.rs"]
        PROTECT["11. Skydd: mjuk gräns<br/>från +6 dBFS,<br/>aldrig över +9 dBFS<br/>src/engine.rs"]
    end

    OUT(["Ljud ut<br/>src/lib.rs"])

    IN --> DRIVE --> NOISE --> UP --> FILTER --> MODE --> LOWCUT --> TONE --> DOWN --> WET --> MIX
    IN --> DRY --> DRYOUT --> MIX
    MIX --> PROTECT --> OUT

    subgraph CTRL["Styrning vid sidan av ljudet"]
        NOTES["Noter från värden<br/>src/lib.rs"]
        TRANSPORT["Värdens tempo och position<br/>src/lib.rs"]
        SEQ["Sequencer: raderna<br/>Gate, Cutoff och Mode<br/>src/sequencer.rs"]
        DETECT["Detektor: anslag i ljudet<br/>src/envelope.rs"]
        ENV["Envelope × Env Amount<br/>och Velocity<br/>src/envelope.rs"]
        KEY["Keytrack med<br/>Note Priority och Glide<br/>src/envelope.rs"]
        VINT["Vintage: drift och<br/>toleranser, egna<br/>för varje kanal<br/>src/vintage.rs"]
        KNOB["Cutoff-ratten,<br/>glider 20 ms<br/>src/filter.rs"]
        CUT["Cutoff i Hz:<br/>ratten × 2^(oktaverna),<br/>20 Hz till 20 kHz<br/>src/engine.rs"]
    end

    NOTES -. "Trigger: Note" .-> ENV
    NOTES -.-> KEY
    IN -. "före Drive" .-> DETECT
    DETECT -. "Trigger: Audio" .-> ENV
    TRANSPORT -.-> SEQ
    SEQ -. "Gate, Trigger: Seq" .-> ENV
    KNOB -.-> CUT
    ENV -. "oktaver" .-> CUT
    KEY -. "oktaver" .-> CUT
    SEQ -. "Cutoff-raden, oktaver" .-> CUT
    VINT -. "oktaver" .-> CUT
    CUT -.-> FILTER
    VINT -. "dämpning och Character" .-> FILTER
    SEQ -. "Mode-raden ersätter ratten" .-> MODE
    IN -. "nivån, i läget Follow" .-> NOISE

    classDef ljud fill:#1f4e79,stroke:#6fb1ee,stroke-width:1.5px,color:#ffffff
    classDef styr fill:#5c3d12,stroke:#f0a13a,stroke-width:1.5px,color:#ffffff
    classDef port fill:#1d5c3a,stroke:#62cf95,stroke-width:2px,color:#ffffff
    class DRIVE,NOISE,DRY,UP,FILTER,MODE,LOWCUT,TONE,DOWN,WET,DRYOUT,MIX,PROTECT ljud
    class NOTES,TRANSPORT,SEQ,DETECT,ENV,KEY,VINT,KNOB,CUT styr
    class IN,OUT port
    style HOST1 fill:#262c36,stroke:#5b6678,color:#f2f5f9
    style OS fill:#262c36,stroke:#5b6678,color:#f2f5f9
    style HOST2 fill:#262c36,stroke:#5b6678,color:#f2f5f9
    style CTRL fill:#262c36,stroke:#5b6678,color:#f2f5f9
    linkStyle default stroke:#8fa3bf,stroke-width:1.8px
```

## Ljudets väg

1. **Drive** höjer nivån in i filtret.
2. **Noise** läggs till efter Drive, så bruset hörs bara i den våta signalen. I läget Follow följer det
   insignalens nivå, mätt före Drive.
3. **Översampling upp.** Vid 1× går signalen rakt igenom. OTA-modellen körs aldrig under 2×, även om 1× är valt.
4. **Huvudfiltret** är Clean eller OTA. Vid ett modellbyte körs båda i 20 ms medan de övertonas.
5. **Mode och BP** blandar filtrets tre utgångar till en signal.
6. **Low Cut** hoppas över helt vid 20 Hz.
7. **Tone** hoppas över helt vid 20 kHz. Drive tas bort före Tone och läggs på igen efteråt, inne i blocket, så att
   Drive inte ändrar Tones mättnad.
8. **Översampling ner** till värdens frekvens.
9. **Drive tas bort och Output läggs på** den våta signalen i samma multiplikation. Den torra signalen får bara Output.
10. **Mix** blandar torr och våt signal. Den torra är fördröjd lika mycket som den våta, så de ligger i fas.
11. **Skyddet** är alltid sist och påverkar bara det som är över +6 dBFS.

## Det som styr

**Cutoff** är rattens värde flyttat av en summa i oktaver: envelope + Keytrack + sequencerns Cutoff-rad + Vintage.

- **Envelope** startas av noter, anslag i ljudet eller sequencerns Gate-rad. Trigger väljer vilket.
- **Keytrack** följer noterna oavsett Trigger. Undantaget är projekt från före 0.10.1, där det kräver Trigger Note tills
  man byter med knappen i fönstret.
- **Sequencern** går efter värdens position och gör ingenting när värden står stilla. Mode-raden ersätter Mode-ratten på de
  steg som har ett värde, så långt som Mode Depth säger.
- **Vintage** flyttar cutoff och ändrar dessutom filtrets dämpning och Character, lite olika för vänster och höger.
  Character används bara av OTA-modellen.

Envelope, Keytrack och sequencerns rader fördröjs med halva översamplingens latens, så att de når filtret samtidigt som
ljudet de hör till. Vintage fördröjs inte, eftersom driften är så långsam.

Low Cut och Tone styrs bara av sina egna kontroller, inte av envelope, Keytrack, sequencer eller Vintage.

## Två saker som är lätta att ta fel på

- **Ladder är inte ett alternativ till OTA.** Den är en av Tones två modeller och kommer efter huvudfiltret. OTA följt av
  Ladder är alltså två filter i rad.
- **Vintage är inget steg i ljudvägen.** Inget ljud går genom det; det ändrar bara huvudfiltrets värden.

## Osäkerheter

Ordningen är läst direkt ur koden, och ingen del av den är gissad. Två saker att känna till:

- Output ritas ofta efter Mix, till exempel i kommentaren överst i `src/engine.rs`. I koden multipliceras Output in i båda
  grenarna före Mix. Resultatet är detsamma.
- Kommentaren överst i `src/low_cut.rs` placerar "÷ Drive" före nedsamplingen. I koden sker det efter (steg 9), och schemat
  följer koden.
