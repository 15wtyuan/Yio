import { ready } from '/yio-preview/lib/boot.js';
import { fillList } from '/yio-preview/lib/fill.js';

await ready;
const senders = ['系统奖励','竞技场','公会战报','好友留言','商会通知','赛季手册'];
const subjects = ['每日登录奖励已发放','本赛季排名结算完毕','公会贡献度更新','你的基地被探访了','本周交易汇总已生成','新赛季手册已解锁','限时活动即将开启','背包已满请及时清理'];
fillList(document.querySelector('#mail-list'), 100, (i, fragment) => {
  const row = fragment.querySelector('[role=listitem]');
  row.querySelector('.mail-from').textContent = senders[i % senders.length];
  const subject = subjects[i % subjects.length];
  row.querySelector('.mail-sub').textContent = subject;
  row.addEventListener('click', () => document.querySelector('#mail-subject').textContent = subject);
});
document.querySelector('#mail-send').addEventListener('click', () => {
  const field = document.querySelector('#mail-reply');
  const input = field.querySelector('textarea') || field;
  const value = input.value ?? input.textContent;
  if (value.trim()) {
    document.querySelector('#mail-status').textContent = '已发送：' + value;
    if ('value' in input) input.value = ''; else input.textContent = '';
  }
});
