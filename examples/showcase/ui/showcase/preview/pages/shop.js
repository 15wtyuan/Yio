import { ready } from '/yio-preview/lib/boot.js';
await ready;
const prices = [6, 30, 98];
let wallet = 4200, price = prices[0];
const balance = document.querySelector('#shop-balance');
const qty = document.querySelector('#buy-qty');
prices.forEach((value, i) => document.querySelector('#buy-' + i).addEventListener('click', () => {
  price = value; qty.setAttribute('aria-valuenow', '1');
  balance.textContent = '余额 ' + wallet;
}));
document.querySelector('#buy-confirm').addEventListener('click', () => {
  const cost = price * Number(qty.getAttribute('aria-valuenow'));
  if (cost > wallet) {
    document.querySelector('#buy-dialog').style.display = 'flex';
    balance.textContent = '余额不足 · ' + wallet;
    return;
  }
  wallet -= cost;
  document.querySelector('#shop-credit').setAttribute('aria-valuenow', wallet);
  balance.textContent = '余额 ' + wallet;
});
