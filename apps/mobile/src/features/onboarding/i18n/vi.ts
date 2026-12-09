import type { en } from './en';

export const vi: typeof en = {
  name: {
    title: 'Tên của bạn là gì?',
    subtitle: 'Đây là tên hiển thị của bạn trên Boilerplate.',
    placeholder: 'Tên',
    hint: 'Chỉ dùng chữ cái, khoảng trắng, dấu gạch ngang và dấu nháy. Bạn có thể đổi sau.',
  },
  errors: {
    INVALID_FIRST_NAME: 'Dùng 1 đến 30 chữ cái; cho phép khoảng trắng, dấu gạch ngang và dấu nháy.',
    TEXT_CONTACT_INFO: 'Tên không được chứa thông tin liên hệ hoặc đường dẫn.',
    ONBOARDING_INCOMPLETE: 'Vẫn còn bước chưa hoàn tất.',
  },
};
