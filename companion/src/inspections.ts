const wallHint =
  "Außenwand abseits der Heizung messen. Immer dieselben Stellen wählen.";
const wall = [
  "Außenwand",
  "Innenwand",
  "Decke über dem Sitzplatz",
  "Boden am Sitzplatz",
  "Boden in der Raummitte",
];
const windows = [
  "Südfenster · Mitte",
  "Südfenster · Unterkante",
  "Seitenfenster · Mitte",
  "Seitenfenster · Unterkante",
  "Vorhang · Raumseite",
];
const panel = [
  "Am Sensor",
  "Vorderseite oben",
  "Vorderseite mittig",
  "Vorderseite unten",
];

export const groups = [
  {
    room: "Schlafzimmer",
    icon: "bed",
    plans: [
      {
        title: "Außenwand",
        points: ["Obere Ecke", "Vergleichsstelle"],
        hint: "Dieselbe gestrichene Ecke messen, dann daneben außerhalb des Luftstroms.",
      },
    ],
  },
  {
    room: "Room of Requirements",
    icon: "desk",
    plans: [
      {
        title: "Wände & Boden",
        hint: wallHint,
        points: [...wall, "Boden unter dem Tisch"],
      },
      { title: "Fenster", points: windows },
      { title: "Heizkörper", points: panel },
    ],
  },
  {
    room: "Wohnzimmer",
    icon: "sofa",
    plans: [
      {
        title: "Wände & Boden",
        hint: wallHint,
        points: [...wall, "Boden an der Balkontür"],
      },
      {
        title: "Fenster & Balkontür",
        points: [
          ...windows,
          "Balkonfenster · Mitte",
          "Balkonfenster · Unterkante",
          "Balkontür unten",
        ],
      },
      { title: "Heizkörper (groß)", points: panel },
      { title: "Heizkörper (klein)", points: panel },
    ],
  },
] as const;
export type Plan = { title: string; points: readonly string[]; hint?: string };
export type Sample = { value: string; time: Date };

export function temperature(text: string) {
  if (/^-?\d{1,2}(,\d{1,2})?$/.test(text)) return text;
}

export function report(
  room: string,
  plan: Plan,
  samples: (Sample | undefined)[],
  context: string[],
) {
  const lines = [
    `IR · ${room} · ${plan.title}`,
    context.filter(Boolean).join(" · "),
  ];
  samples.forEach((sample, index) => {
    if (sample)
      lines.push(
        `${sample.time.toISOString()} · ${plan.points[index]}: ${sample.value} °C`,
      );
  });
  return lines.filter(Boolean).join("\n");
}
