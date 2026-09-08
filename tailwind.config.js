/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index-*.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        // Neutral charcoal surfaces — deliberately not blue-tinted; the accent carries the colour.
        base: {
          950: "#0a0a0c",
          900: "#101013",
          850: "#16161a",
          800: "#1c1c21",
          700: "#26262c",
          600: "#33333b",
          500: "#4a4a55",
        },
        accent: {
          300: "#93c0ff",
          400: "#5b9dff",
          500: "#3b82f6",
          600: "#2f7ef7",
          700: "#1d4ed8",
        },
        danger: {
          400: "#f8848d",
          500: "#f0616d",
        },
        success: {
          500: "#22c55e",
        },
        warn: {
          500: "#f5b544",
        },
      },
      fontFamily: {
        sans: [
          "Segoe UI Variable Display",
          "Segoe UI",
          "Inter",
          "system-ui",
          "sans-serif",
        ],
        mono: ["Cascadia Mono", "Consolas", "ui-monospace", "monospace"],
      },
      boxShadow: {
        panel: "0 18px 50px -12px rgba(0,0,0,0.75)",
        pop: "0 12px 32px -8px rgba(0,0,0,0.6)",
      },
      animation: {
        "fade-in": "fadeIn 120ms ease-out",
        "pop-in": "popIn 140ms cubic-bezier(0.16,1,0.3,1)",
        shake: "shake 380ms cubic-bezier(0.36,0.07,0.19,0.97)",
      },
      keyframes: {
        fadeIn: { from: { opacity: 0 }, to: { opacity: 1 } },
        popIn: {
          from: { opacity: 0, transform: "scale(0.98) translateY(4px)" },
          to: { opacity: 1, transform: "scale(1) translateY(0)" },
        },
        shake: {
          "10%, 90%": { transform: "translateX(-2px)" },
          "20%, 80%": { transform: "translateX(4px)" },
          "30%, 50%, 70%": { transform: "translateX(-7px)" },
          "40%, 60%": { transform: "translateX(7px)" },
        },
      },
    },
  },
  plugins: [],
};
