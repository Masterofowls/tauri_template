const TEXTS = {
  en: {
    starting: 'Starting…',
    restarting: 'The backend stopped. Starting it again…',
    notStarted: 'The backend did not start.',
    exited: 'The backend stopped.',
    timeout: 'The backend did not answer in time.',
    restart: 'Try again',
    log: 'Open log folder',
  },
  ru: {
    starting: 'Запуск…',
    restarting: 'Backend остановился. Запускаем его снова…',
    notStarted: 'Backend не запустился.',
    exited: 'Backend остановился.',
    timeout: 'Backend не ответил вовремя.',
    restart: 'Повторить',
    log: 'Открыть папку журнала',
  },
};

const { desktop } = window;
const element = (id) => document.getElementById(id);

function draw({ backend, language, name }) {
  const texts = TEXTS[language];
  const failed = backend.state === 'failed';
  document.documentElement.lang = language;
  document.title = name;
  element('spinner').hidden = failed;
  element('spinner').style.display = failed ? 'none' : '';
  element('status').textContent = failed
    ? texts[backend.code]
    : texts[backend.state === 'restarting' ? 'restarting' : 'starting'];
  element('detail').textContent = failed && backend.code !== 'timeout' ? backend.detail : '';
  element('detail').hidden = !element('detail').textContent;
  element('actions').hidden = !failed;
  element('restart').textContent = texts.restart;
  element('log').textContent = texts.log;
}

element('restart').addEventListener('click', () => desktop.restartBackend());
element('log').addEventListener('click', () => desktop.openLogFolder());
desktop.subscribe(draw);
draw(desktop.getState());
