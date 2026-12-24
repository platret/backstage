const said = document.querySelector('[data-said]');

function select(code) {
  const range = document.createRange();
  range.selectNodeContents(code);
  getSelection().removeAllRanges();
  getSelection().addRange(range);
}

document.querySelectorAll('[data-copy]').forEach((button) => {
  const code = document.getElementById(button.dataset.copy);
  const words = button.querySelector('[data-words]');
  let clearing = 0;
  button.addEventListener('click', async () => {
    clearTimeout(clearing);
    said.textContent = '';
    try {
      await navigator.clipboard.writeText(code.textContent.trim().replace(/\s+/g, ' '));
      button.classList.add('copied');
      words.textContent = 'Copied';
      said.textContent = `${button.dataset.name} command copied`;
    } catch {
      select(code);
      words.textContent = 'Selected';
      said.textContent = 'Copying is blocked here. The command is selected, so copy it yourself.';
    }
    clearing = setTimeout(() => {
      button.classList.remove('copied');
      words.textContent = 'Copy';
      said.textContent = '';
    }, 2500);
  });
});
