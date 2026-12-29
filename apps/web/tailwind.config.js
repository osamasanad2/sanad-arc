/** @type {import('tailwindcss').Config} */
export default {
  // SA-043: dark: variants must follow the app theme (.dark on root),
  // not the OS prefers-color-scheme (owner: invisible Animation text).
  darkMode: 'class',
  content: ['./index.html', './src/**/*.{js,ts,jsx,tsx}'],
  theme: {
    extend: {},
  },
  plugins: [],
};
