{
  render(element, rows, { href }) {
    const list = document.createElement('ul');
    for (const row of rows) {
      const item = document.createElement('li');
      const link = document.createElement('a');
      link.href = href(row.id);
      link.textContent = String(row._title ?? row.id);
      item.append(link);
      list.append(item);
    }
    element.append(list);
  }
}
