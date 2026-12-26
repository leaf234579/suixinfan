/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        lavender: {
          50: "#F5EEFA",
          100: "#E8E0F3",
          300: "#D4C6E8",
          400: "#C5B4E0",
          500: "#B8A9C9",
          600: "#9B8BB8",
          700: "#8B7BA8",
          800: "#6B5B7F",
        },
        success: "#7CB87C",
        warning: "#E8A84C",
        error: "#D46464",
      },
      fontFamily: {
        artistic: [
          "Playfair Display",
          "Noto Serif SC",
          "Source Han Serif SC",
          "STSong",
          "SimSun",
          "Georgia",
          "Times New Roman",
          "serif",
        ],
        ui: [
          "Inter",
          "PingFang SC",
          "Microsoft YaHei",
          "Segoe UI",
          "sans-serif",
        ],
      },
      borderRadius: {
        sm: "12px",
        md: "18px",
        lg: "24px",
        xl: "32px",
      },
      boxShadow: {
        window: "0 8px 32px rgba(107, 91, 127, 0.25)",
        card: "0 4px 16px rgba(107, 91, 127, 0.15)",
        result: "0 10px 40px rgba(107, 91, 127, 0.30)",
      },
      keyframes: {
        "window-in": {
          "0%": { opacity: "0", transform: "scale(0.95)" },
          "100%": { opacity: "1", transform: "scale(1)" },
        },
        "window-out": {
          "0%": { opacity: "1", transform: "scale(1)" },
          "100%": { opacity: "0", transform: "scale(0.95)" },
        },
        "result-pop": {
          "0%": { opacity: "0", transform: "scale(0.6) translateY(24px)" },
          "60%": { opacity: "1", transform: "scale(1.03) translateY(-4px)" },
          "100%": { opacity: "1", transform: "scale(1) translateY(0)" },
        },
        pulse: {
          "0%, 100%": { opacity: "1" },
          "50%": { opacity: "0.35" },
        },
      },
      animation: {
        "window-in": "window-in 200ms ease-out",
        "window-out": "window-out 150ms ease-in",
        "result-pop": "result-pop 300ms cubic-bezier(.34,1.56,.64,1)",
        "pulse-soft": "pulse 1.2s linear infinite",
      },
    },
  },
  plugins: [],
};
