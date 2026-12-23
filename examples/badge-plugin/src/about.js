activeadmin.page('example-badge', {
  render(el) {
    activeadmin.request('example-badge/about').then(({ text }) => {
      el.textContent = text;
    });
  },
});
