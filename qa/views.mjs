import { setup } from './harness.mjs';
const {page,shot,nav,seed,finish}=await setup();
try{
  await shot('welcome');
  await shot('welcome-small',740,560);
  await shot('welcome-mobile',390,844);
  await page.setViewportSize({width:1180,height:780});
  await page.locator('#quick-url').fill('https://example.org/vpn');
  if(await page.locator('.welcome .mode-select').count())throw new Error('Unwanted mode switch on first run');
  await shot('welcome-link');
  await page.locator('#quick-url').fill('');
  await seed();
  await shot('main');
  await page.locator('.hero .mode-select select').click();
  await shot('mode-menu');
  await page.keyboard.press('Escape');
  await shot('main-wide',1440,900);
  await shot('main-small',740,560);
  await shot('main-mobile',390,844);
  await page.setViewportSize({width:1180,height:780});
  await page.getByRole('button',{name:'Добавить',exact:true}).click();
  await shot('import');await page.keyboard.press('Escape');
  await page.locator('.source-button').click();
  await page.locator('.group-card').first().waitFor();
  await shot('groups');await page.keyboard.press('Escape');
  for(const [name,file] of [['Маршруты','routes'],['Трафик','traffic'],['Журнал','logs'],['Настройки','settings']]){
    await nav(name); await shot(file);
    if(file==='routes'){
      await page.getByRole('button',{name:'Приложения',exact:true}).click();
      await page.locator('.app-choice').first().click();
      await shot('apps');await page.keyboard.press('Escape');
      await page.getByRole('button',{name:'Добавить правило',exact:true}).click();
      await shot('rule-editor');await page.keyboard.press('Escape');
    }
  }
  for(const [title,slug] of [['Бордовая','wine'],['Светлая','light']]){
    await page.getByRole('button',{name:title,exact:true}).click();
    await page.locator('.shell.'+slug).waitFor();
    await nav('Подключение');
    await shot(slug);
    await nav('Настройки');
  }
  console.log('View checks complete');
}finally{await finish();}
