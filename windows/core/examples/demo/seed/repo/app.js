const basket = new Map();

async function start() {
  const menu = await (await fetch('menu.json')).json();
  const list = document.getElementById('menu');
  for (const item of menu.items) {
    const li = document.createElement('li');
    li.innerHTML = `<img src="photos/${item.id}.png" alt=""><span>${item.name}</span><b>${item.price}원</b>`;
    li.addEventListener('click', () => add(item.id));
    list.append(li);
  }
}

function add(id) {
  basket.set(id, (basket.get(id) ?? 0) + 1);
}

start();
