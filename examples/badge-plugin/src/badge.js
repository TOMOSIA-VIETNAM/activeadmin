{
  show(element, value) {
    const badge = document.createElement('span');
    badge.className = 'example-text-badge';
    badge.textContent = String(value ?? '');
    element.append(badge);
  }
}
